//! The shared chat's Claude: a `claude -p` session of its own (agent.rs), apart from every conversation in Harness.
//! It starts with no settings, no plugins and no tools but `read_delivered` (tools.rs `/chat`), which gives it only
//! what people in the chat delivered. Only messages that mention @Claude go to it; each answer it gives is posted to
//! the chat.

use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::db::shared::{self, Delivery};
use crate::{accounts, tmux, tools, with_db, Db};

/// The agent's name, so its handle is `json:harness-chat` and its folder `<app data>/agents/harness-chat`.
const NAME: &str = "harness-chat";
/// The model it answers with.
const MODEL: &str = "sonnet";
/// The name its answers carry in the chat.
pub const CLAUDE_NAME: &str = "Claude";

fn handle() -> String {
    format!("{}{NAME}", crate::agent::PREFIX)
}

/// Whether `text` asks Claude: it holds "@Claude", in any case, not run on into a longer word.
pub fn mentions_claude(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.match_indices("@claude").any(|(i, m)| !lower[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
}

/// What `read_delivered` gives: every delivery not withdrawn, each under its pane's name and what kind of part of
/// Harness it is. A conversation's log is delivered up to the time of its last entry; anything else as it was when
/// delivered.
pub fn delivered_text(deliveries: &[Delivery]) -> String {
    if deliveries.is_empty() {
        return "Nothing has been delivered to you. Ask someone in the chat to deliver a part of Harness: a conversation, a \
                brief, a pull request or a file."
            .into();
    }
    deliveries.iter().map(delivery_text).collect::<Vec<_>>().join("\n\n")
}

fn delivery_text(d: &Delivery) -> String {
    let when = match d.kind.as_str() {
        "log" | "assistant" => format!("up to {}", d.last_time),
        _ => format!("as it was at {}", d.last_time),
    };
    format!("## {} ({}, delivered by {}, {when})\n\n{}", d.name, kind_name(&d.kind), d.by_name, d.text)
}

/// What a delivery of pane `kind` is, in words.
fn kind_name(kind: &str) -> &str {
    match kind {
        "log" => "a conversation",
        "assistant" => "the assistant's conversation",
        "brief" => "a queue item",
        "archived" => "an archived queue item",
        "pr" => "a pull request",
        "branch-diff" => "a file a branch changed",
        "file" => "a file",
        "artifact" => "an artifact",
        "metrics" => "a project's metrics",
        _ => "a part of Harness",
    }
}

/// What a new delivery holds: the lines of a conversation's log after the last delivered.
#[derive(Debug, PartialEq)]
pub struct Fresh {
    pub text: String,
    pub entries: i64,
    /// The time of the last line, where the next delivery starts.
    pub last_time: String,
}

/// The lines of `log`, (time, text) pairs from sessions.rs `plain_log`, with a time after `after`; None when there
/// are none.
pub fn fresh(log: &[(String, String)], after: Option<&str>) -> Option<Fresh> {
    let new: Vec<&(String, String)> = log.iter().filter(|(t, _)| after.is_none_or(|a| t.as_str() > a)).collect();
    let last_time = new.last()?.0.clone();
    Some(Fresh { text: new.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n\n"), entries: new.len() as i64, last_time })
}

/// The answers in `bytes`, a part of the agent's outbox: what each `result` line says (see `answer`). Returns them and
/// how many bytes were whole lines; a last line without its line break is left for the next read.
pub fn answers(bytes: &[u8]) -> (Vec<String>, usize) {
    let Some(end) = bytes.iter().rposition(|b| *b == b'\n').map(|n| n + 1) else { return (vec![], 0) };
    let texts = String::from_utf8_lossy(&bytes[..end])
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["type"] == "result")
        .map(|v| answer(&v))
        .collect();
    (texts, end)
}

/// What a `result` line posts: its text; for an error, what went wrong, so a usage limit or a failed run shows in the
/// chat.
fn answer(result: &Value) -> String {
    let text = result["result"].as_str().map(str::trim).unwrap_or_default();
    if result["is_error"] != true {
        return if text.is_empty() { "I could not answer that.".into() } else { text.into() };
    }
    let errors = result["errors"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::trim).collect::<Vec<_>>().join("; ");
    let subtype = result["subtype"].as_str().unwrap_or_default();
    let why = [text, errors.as_str(), subtype].into_iter().find(|w| !w.is_empty());
    match why {
        Some(why) => format!("Claude hit an error: {why}"),
        None => "Claude hit an error with no details.".into(),
    }
}

/// Its instructions: who is in the chat, and that it knows only what was delivered.
fn prompt(owner: &str) -> String {
    format!(
        "You are Claude in a chat between {owner} and the people {owner} invited to read their Harness, an app that runs \
         Claude Code conversations and a queue of work. Each message reaches you as \"<name>: <text>\", and only when it \
         mentions @Claude. Answer the last message, briefly, in plain words. All you know about Harness is what people \
         delivered to you: call read_delivered each time you are asked, as deliveries are added and withdrawn. When it \
         does not hold the answer, say so and ask for that part of Harness (a conversation, a brief, a pull request, a file) \
         to be delivered. You cannot change anything."
    )
}

/// The `claude` command it runs with: no settings sources, no tools but `read_delivered`, nothing else allowed.
fn command_line(mcp_config: &str, owner: &str) -> String {
    format!(
        "claude --setting-sources '' --strict-mcp-config --mcp-config {} --tools '' --allowedTools {} --permission-mode dontAsk \
         --disable-slash-commands --model {MODEL} --append-system-prompt {}",
        tmux::shell_quote(mcp_config),
        tmux::shell_quote(&tools::chat_allowed()),
        tmux::shell_quote(&prompt(owner)),
    )
}

/// Whether its session was started since the app started: one from an earlier start holds an old token.
static STARTED: Mutex<bool> = Mutex::new(false);

/// Whether the chat's Claude starts afresh: it is not `running` (or was started before this app start), or the account
/// it runs on (`current`) is at its usage limit and `next`, the one Automatic picks, is not.
fn restarts(running: bool, current: &str, next: &str, limited: impl Fn(&str) -> bool) -> bool {
    !running || crate::queue::moves_off_limit(true, limited(current), limited(next))
}

/// Sends `text` from `name` to the chat's Claude, starting it first when it is not running, on the account Automatic
/// picks (`accounts::pick`). Blocks.
pub fn ask(app: &AppHandle, owner: &str, name: &str, text: &str) -> Result<(), String> {
    if app.try_state::<tools::Tools>().is_none() {
        return Err("Claude's tool did not start with Harness. Quit Harness and open it again.".into());
    }
    let h = handle();
    let usage = crate::commands::settings::usage_dir(app)?;
    let next = with_db(&app.state::<Db>(), |c| accounts::pick(c, Some(accounts::AUTO), &usage))?;
    let current = crate::agent::account(&h).unwrap_or_else(|| accounts::MAIN.into());
    let now = crate::usage::now();
    let limited = |a: &str| crate::usage::limited_until(&usage, a, now).is_some();
    let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    if restarts(*started && crate::agent::alive(&h), &current, &next, limited) {
        crate::agent::stop(&h)?;
        // An empty folder of its own, so it starts in no project.
        let folder = crate::commands::settings::data_dir(app)?.join("chat-claude");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let command = command_line(&tools::chat_config_file(app)?.to_string_lossy(), owner);
        let login = accounts::login(&app.state::<Db>(), &next)?;
        crate::agent::start(NAME, &folder.to_string_lossy(), &login, &command, None)?;
        *started = true;
    }
    crate::agent::send(&h, &[], &format!("{name}: {text}"))
}

/// Ends the chat's Claude, so the next @Claude starts a fresh one that knows nothing of the chat before. `watch` keeps
/// reading the outbox, which the next start appends to.
pub fn stop() -> Result<(), String> {
    let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    crate::agent::stop(&handle())?;
    *started = false;
    Ok(())
}

/// Starts the thread that posts each answer the chat's Claude gives, read from its outbox every second. Answers
/// written before this app start were posted then.
pub fn watch(app: AppHandle) {
    let Ok(outbox) = crate::agent::outbox(&handle()) else { return };
    std::thread::spawn(move || {
        let mut offset = std::fs::metadata(&outbox).map_or(0, |m| m.len());
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let Ok(bytes) = std::fs::read(&outbox) else { continue };
            // The folder was made afresh.
            if (bytes.len() as u64) < offset {
                offset = 0;
            }
            let (texts, read) = answers(&bytes[offset as usize..]);
            offset += read as u64;
            for text in texts {
                let _ = with_db(&app.state::<Db>(), |c| shared::post(c, shared::CLAUDE, CLAUDE_NAME, &text, "claude", None));
            }
        }
    });
}

#[cfg(test)]
mod tests;
