//! Each chat's Claude: a `claude -p` session of its own (agent.rs), apart from every conversation in Harness and from
//! the other chats. It starts with no settings, no plugins and no tools but the read-only ones tools.rs `/chat` serves,
//! which reach only the projects in its chat's context. Only messages that mention @Claude go to it; each answer it
//! gives is posted to its chat.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::Connection;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::db::shared;
use crate::{accounts, tmux, tools, with_db, Db};

/// The model it answers with.
const MODEL: &str = "sonnet";
/// The name its answers carry in the chat.
pub const CLAUDE_NAME: &str = "Claude";

/// Chat `chat`'s agent name, so its handle is `json:harness-chat-<chat>` and its folder
/// `<app data>/agents/harness-chat-<chat>`.
fn name(chat: i64) -> String {
    format!("harness-chat-{chat}")
}

fn handle(chat: i64) -> String {
    format!("{}{}", crate::agent::PREFIX, name(chat))
}

/// Whether `text` asks Claude: it holds "@Claude", in any case, not run on into a longer word.
pub fn mentions_claude(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.match_indices("@claude").any(|(i, m)| !lower[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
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

/// Its instructions: who is in the chat, and that it reads only the chat's projects, with its tools.
fn prompt(owner: &str) -> String {
    format!(
        "You are Claude in a chat between {owner} and the people {owner} invited to read some projects in their Harness, \
         an app that runs Claude Code conversations and a queue of work for each project. Each message reaches you as \
         \"<name>: <text>\", and only when it mentions @Claude. Answer the last message, briefly, in plain words. Your \
         tools read the projects in this chat and nothing else: call list_chat_projects first, then search_tickets, \
         read_transcript, list_pull_requests, read_pull_request, summarise_pane and search_pane to find the answer. \
         set_view shows everyone in the chat what you point at. The projects can change between messages, so do not \
         rely on what an earlier call said about them. When your tools do not hold the answer, say so. You cannot \
         change anything."
    )
}

/// The `claude` command it runs with: no settings sources, no tools but its chat's, nothing else allowed.
fn command_line(mcp_config: &str, owner: &str) -> String {
    format!(
        "claude --setting-sources '' --strict-mcp-config --mcp-config {} --tools '' --allowedTools {} --permission-mode dontAsk \
         --disable-slash-commands --model {MODEL} --append-system-prompt {}",
        tmux::shell_quote(mcp_config),
        tmux::shell_quote(&tools::chat_allowed()),
        tmux::shell_quote(&prompt(owner)),
    )
}

/// The chats whose Claude was started since the app started: one from an earlier start holds an old token.
static STARTED: Mutex<Vec<i64>> = Mutex::new(Vec::new());

/// Whether a chat's Claude starts afresh: it is not `running` (or was started before this app start), or the account
/// it runs on is at its switch threshold (`current_limited`) and the one Automatic picks is not (`next_limited`).
fn restarts(running: bool, current_limited: bool, next_limited: bool) -> bool {
    !running || crate::queue::moves_off_limit(true, current_limited, next_limited)
}

/// Sends `text` from `name` to chat `chat`'s Claude, starting it first when it is not running, on the account
/// Automatic picks (`accounts::pick`). Blocks.
pub fn ask(app: &AppHandle, chat: i64, owner: &str, name: &str, text: &str) -> Result<(), String> {
    if app.try_state::<tools::Tools>().is_none() {
        return Err("Claude's tools did not start with Harness. Quit Harness and open it again.".into());
    }
    with_db(&app.state::<Db>(), |c| shared::open_chat(c, chat))?;
    let h = handle(chat);
    let current = crate::agent::account(&h).unwrap_or_else(|| accounts::MAIN.into());
    let now = crate::usage::now();
    let (next, current_limited, next_limited) = with_db(&app.state::<Db>(), |c| {
        let next = accounts::pick(c, Some(accounts::AUTO))?;
        Ok((next.clone(), accounts::at_threshold(c, &current, now)?, accounts::at_threshold(c, &next, now)?))
    })?;
    let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    if restarts(started.contains(&chat) && crate::agent::alive(&h), current_limited, next_limited) {
        crate::agent::stop(&h)?;
        // An empty folder of its own, so it starts in no project.
        let folder = crate::commands::settings::data_dir(app)?.join("chat-claude").join(chat.to_string());
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let command = command_line(&tools::chat_config(app, chat)?.to_string_lossy(), owner);
        let login = accounts::login(&app.state::<Db>(), &next)?;
        crate::agent::start(&self::name(chat), &folder.to_string_lossy(), &login, &command, None)?;
        if !started.contains(&chat) {
            started.push(chat);
        }
    }
    crate::agent::send(&h, &[], &format!("{name}: {text}"))
}

/// Ends chat `chat`'s Claude and takes back its tools' token, so the next @Claude starts a fresh one that knows
/// nothing of the chat before. `watch` keeps reading the outbox, which the next start appends to.
pub fn stop(app: &AppHandle, chat: i64) -> Result<(), String> {
    stop_agent(chat)?;
    tools::forget_chat(app, chat);
    Ok(())
}

/// Ends chat `chat`'s Claude, so the next @Claude starts it afresh.
fn stop_agent(chat: i64) -> Result<(), String> {
    let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    crate::agent::stop(&handle(chat))?;
    started.retain(|c| *c != chat);
    Ok(())
}

/// Starts the thread that posts each answer a chat's Claude gives, read from its outbox every second. Answers written
/// before this app start were posted then.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut offsets: HashMap<i64, u64> = HashMap::new();
        // The chats whose last try to post failed, so an error that lasts is logged once and not every second.
        let mut failing: HashSet<i64> = HashSet::new();
        let mut first = true;
        loop {
            let chats: HashSet<i64> = with_db(&app.state::<Db>(), shared::chats).unwrap_or_default().into_iter().map(|c| c.id).collect();
            offsets.retain(|id, _| chats.contains(id));
            failing.retain(|id| chats.contains(id));
            for chat in chats {
                let Ok(outbox) = crate::agent::outbox(&handle(chat)) else { continue };
                // At app start, what is already in an outbox was posted then; a chat started since has a new outbox.
                let offset = offsets.entry(chat).or_insert_with(|| if first { std::fs::metadata(&outbox).map_or(0, |m| m.len()) } else { 0 });
                match post_new(&app.state::<Db>(), chat, &outbox, offset) {
                    Ok(()) => {
                        failing.remove(&chat);
                    }
                    Err(e) if failing.insert(chat) => eprintln!("Could not post Claude's answers to chat {chat}, trying again every second: {e}"),
                    Err(_) => {}
                }
            }
            first = false;
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Posts the answers in `outbox` past `offset` to chat `chat`, and moves `offset` past them once they are saved; after an
/// error it stays, so the next call posts them.
fn post_new(db: &Db, chat: i64, outbox: &std::path::Path, offset: &mut u64) -> Result<(), String> {
    let Ok(bytes) = std::fs::read(outbox) else { return Ok(()) };
    // The folder was made afresh.
    if (bytes.len() as u64) < *offset {
        *offset = 0;
    }
    let (texts, read) = answers(&bytes[*offset as usize..]);
    if !texts.is_empty() {
        with_db(db, |c| post_answers(c, chat, &texts))?;
    }
    *offset += read as u64;
    Ok(())
}

/// Posts all of `texts` to chat `chat`, or none after an error, so trying again posts none twice.
fn post_answers(c: &Connection, chat: i64, texts: &[String]) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
    for text in texts {
        shared::post(&tx, chat, shared::CLAUDE, CLAUDE_NAME, text, "claude")?;
    }
    tx.commit().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
