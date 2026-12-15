//! Agents that run as `claude -p` with stream-json input and output, instead of in a tmux pane. Each has a folder
//! `<app data>/agents/<name>/` holding `inbox.jsonl` (what Harness sends; `tail -f` feeds it to Claude's stdin),
//! `outbox.jsonl` (Claude's stdout), `stderr.log`, and `pid` (the process group). Its handle, stored where a tmux pane
//! id goes (`queue_items.worker_pane`), is `json:<name>`.

use claude_codes::{
    ClaudeInput, ClaudeOutput, ContentBlock, ControlRequest, ControlRequestPayload, ImageBlock, ImageSource, ImageSourceType, InitializeRequest, MediaType,
    TextBlock, ToolPermissionRequest,
};
use rusqlite::Connection;
use crate::accounts::{Kind, Login};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::Duration;

pub const PREFIX: &str = "json:";
/// The flags that make `claude` talk stream-json on stdin and stdout and ask Harness for permissions.
const FLAGS: &str = "-p --verbose --input-format stream-json --output-format stream-json --permission-prompt-tool stdio";

static ROOT: OnceLock<PathBuf> = OnceLock::new();
/// usage.rs's folder, which `tail` writes the accounts' usage into.
static USAGE: OnceLock<PathBuf> = OnceLock::new();

/// Sets the folder the agents' folders go in, `<app data>/agents`, and the usage folder, `<app data>/usage` (see
/// `commands::settings::usage_dir`). Called once at app start.
pub fn init(data: &Path) {
    let _ = ROOT.set(data.join("agents"));
    let _ = USAGE.set(data.join("usage"));
}

pub fn is_json(handle: &str) -> bool {
    handle.starts_with(PREFIX)
}

/// The folder of agent `handle`. Handles come from the page and the phone, so the name is checked to be a plain
/// folder name.
fn dir(handle: &str) -> Result<PathBuf, String> {
    let name = handle.strip_prefix(PREFIX).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
    let name = name.ok_or("This is not an agent Harness runs.")?;
    Ok(ROOT.get().ok_or("Agents are not set up yet.")?.join(name))
}

pub(crate) fn outbox(handle: &str) -> Result<PathBuf, String> {
    Ok(dir(handle)?.join("outbox.jsonl"))
}

/// Starts agent `name` in `folder` signed in with `login`, running
/// `command`: a `claude …` command line (without `exec`), to which the stream-json flags are added. The inbox starts
/// afresh with `initialize`, then `first` as a user message if given; the outbox is appended to, so an offset into it
/// stays good across restarts. Returns the agent's handle.
pub fn start(name: &str, folder: &str, login: &Login, command: &str, first: Option<&str>) -> Result<String, String> {
    let handle = format!("{PREFIX}{name}");
    let dir = dir(&handle)?;
    if alive(&handle) {
        return Err("This agent is running already.".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    write_first_inbox(&dir, first)?;
    let script = compose_claude_script(&dir, command)?;
    let mut child = prepare_claude_process(&script, folder, login, &handle).spawn().map_err(|e| format!("Could not start claude: {e}"))?;
    std::fs::write(dir.join("pid"), child.id().to_string()).map_err(|e| e.to_string())?;
    write_login(&dir, login)?;
    // Reaped here, so an ended agent is not left a zombie that `alive` would count.
    std::thread::spawn(move || child.wait());
    Ok(handle)
}

/// Notes in `dir` the account and kind the agent runs on, for `account` and `kind` to read back.
fn write_login(dir: &Path, login: &Login) -> Result<(), String> {
    std::fs::write(dir.join("account"), &login.account).map_err(|e| e.to_string())?;
    let kind = serde_json::to_string(&login.kind).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("kind"), kind).map_err(|e| e.to_string())
}

/// Starts the inbox afresh: `initialize`, then `first` as a user message if given.
fn write_first_inbox(dir: &Path, first: Option<&str>) -> Result<(), String> {
    let init = ClaudeInput::ControlRequest(ControlRequest { request_id: format!("initialize-{}", uuid::Uuid::new_v4()), request: ControlRequestPayload::Initialize(InitializeRequest { hooks: None }) });
    let mut inbox = line(&init)?;
    if let Some(text) = first {
        inbox += &line(&user_message(text, vec![]))?;
    }
    std::fs::write(dir.join("inbox.jsonl"), inbox).map_err(|e| e.to_string())
}

/// The shell script that feeds the inbox to `command`'s claude and appends its output to the outbox and stderr.log.
fn compose_claude_script(dir: &Path, command: &str) -> Result<String, String> {
    let without_exec = command.strip_prefix("exec ").unwrap_or(command);
    let claude_args = without_exec.strip_prefix("claude ").ok_or("The command does not start claude.")?;
    let quoted = |f: &str| crate::tmux::shell_quote(&dir.join(f).to_string_lossy());
    // When claude ends, `tail` would wait for the next line of the inbox: `kill 0` ends the whole group at once.
    Ok(format!("tail -n +1 -f {} | claude {} >> {} 2>> {}; kill -TERM 0", quoted("inbox.jsonl"), args(claude_args), quoted("outbox.jsonl"), quoted("stderr.log")))
}

/// `/bin/sh` running `script` in `folder` as a process group of its own, signed in with `login`.
fn prepare_claude_process(script: &str, folder: &str, login: &Login, handle: &str) -> Command {
    let mut process = Command::new("/bin/sh");
    process.args(["-c", script])
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .env("HARNESS_ACCOUNT", &login.account)
        // How `harness queue add` and the other commands find the item they run for (main.rs `caller_pane`).
        .env("HARNESS_PANE", handle)
        .env_remove("TMUX_PANE")
        .env("CLAUDE_CODE_AUTO_COMPACT_WINDOW", crate::tmux::AUTO_COMPACT_WINDOW)
        .env("CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", crate::tmux::IDLE_COMPACT_MIN_TOKENS);
    login.apply(&mut process);
    process
}

/// The arguments `claude` runs with: FLAGS, then the command's own.
/// `-p` starts in `default` mode, which sends every tool call to the card; the terminal's mode with none set is `auto`.
fn args(claude: &str) -> String {
    if claude.contains("--permission-mode") { format!("{FLAGS} {claude}") } else { format!("{FLAGS} --permission-mode auto {claude}") }
}

/// The account agent `handle` was last started on.
pub fn account(handle: &str) -> Option<String> {
    std::fs::read_to_string(dir(handle).ok()?.join("account")).ok()
}

/// The kind of the account agent `handle` was last started on: Claude when the agent predates the `kind` file.
fn kind(handle: &str) -> Kind {
    let saved = dir(handle).ok().and_then(|d| std::fs::read_to_string(d.join("kind")).ok());
    saved.and_then(|k| serde_json::from_str(&k).ok()).unwrap_or_default()
}

/// The agent's process group, if it is still running. The group leader's command line must name the agent's inbox,
/// so a pid reused by another program after a restart of the Mac never counts.
fn group(handle: &str) -> Option<i32> {
    let dir = dir(handle).ok()?;
    let pgid: i32 = std::fs::read_to_string(dir.join("pid")).ok()?.trim().parse().ok().filter(|p| *p > 1)?;
    // SAFETY: signal 0 only checks that the group exists.
    if unsafe { libc::killpg(pgid, 0) } != 0 {
        return None;
    }
    let out = Command::new("ps").args(["-ww", "-o", "command=", "-p", &pgid.to_string()]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).contains(&*dir.join("inbox.jsonl").to_string_lossy()).then_some(pgid)
}

pub fn alive(handle: &str) -> bool {
    group(handle).is_some()
}

/// Ends agent `handle`: its shell, `tail` and `claude`.
pub fn stop(handle: &str) -> Result<(), String> {
    if let Some(pgid) = group(handle) {
        // SAFETY: plain kill(2) on a group checked to be this agent's.
        unsafe { libc::killpg(pgid, libc::SIGTERM) };
        // Waits up to 3 s, so a restart right after does not find the agent still running.
        for _ in 0..30 {
            if !alive(handle) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        unsafe { libc::killpg(pgid, libc::SIGKILL) };
    }
    Ok(())
}

/// The handles of the agents running now.
pub fn live() -> HashSet<String> {
    let Some(Ok(entries)) = ROOT.get().map(std::fs::read_dir) else { return HashSet::new() };
    entries.flatten().filter_map(|e| Some(format!("{PREFIX}{}", e.file_name().to_str()?))).filter(|h| alive(h)).collect()
}

fn line(input: &impl serde::Serialize) -> Result<String, String> {
    Ok(serde_json::to_string(input).map_err(|e| e.to_string())? + "\n")
}

/// Appends one message to the inbox in a single write, so `tail` never passes on half a line.
fn write(handle: &str, input: &impl serde::Serialize) -> Result<(), String> {
    if !alive(handle) {
        return Err("This agent is no longer running.".into());
    }
    let mut f = std::fs::OpenOptions::new().append(true).open(dir(handle)?.join("inbox.jsonl")).map_err(|e| e.to_string())?;
    f.write_all(line(input)?.as_bytes()).map_err(|e| e.to_string())
}

fn user_message(text: &str, images: Vec<ImageBlock>) -> ClaudeInput {
    let mut blocks: Vec<ContentBlock> = images.into_iter().map(ContentBlock::Image).collect();
    if !text.is_empty() {
        blocks.push(ContentBlock::Text(TextBlock { text: text.into(), citations: vec![] }));
    }
    let mut input = ClaudeInput::user_message_blocks(blocks, uuid::Uuid::nil());
    // The CLI runs one session per process, so the message goes to whichever that is.
    if let ClaudeInput::User(m) = &mut input {
        m.session_id = None;
    }
    input
}

/// Sends `text` with `images` (saved image paths) as one user message, each image a base64 block.
pub fn send(handle: &str, images: &[String], text: &str) -> Result<(), String> {
    use ct_codecs::{Base64, Encoder};
    let blocks = images
        .iter()
        .map(|path| {
            let bytes = std::fs::read(path).map_err(|e| format!("Could not read {path}: {e}"))?;
            let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
            let media = match ext.as_str() {
                "jpg" | "jpeg" => MediaType::Jpeg,
                "gif" => MediaType::Gif,
                "webp" => MediaType::Webp,
                _ => MediaType::Png,
            };
            let data = Base64::encode_to_string(bytes).map_err(|e| e.to_string())?;
            Ok(ImageBlock { source: ImageSource { source_type: ImageSourceType::Base64, media_type: media, data } })
        })
        .collect::<Result<Vec<_>, String>>()?;
    write(handle, &user_message(text, blocks))
}

/// Sends a control request with body `request` (`{"subtype": …}`); its answer comes back in the outbox.
pub fn control(handle: &str, request: Value) -> Result<(), String> {
    write(handle, &json!({ "type": "control_request", "request_id": format!("harness-{}", uuid::Uuid::new_v4()), "request": request }))
}

/// Stops the turn Claude is in, as Escape does in a terminal.
pub fn interrupt(handle: &str) -> Result<(), String> {
    write(handle, &ClaudeInput::interrupt(format!("interrupt-{}", uuid::Uuid::new_v4())))
}

pub fn set_model(handle: &str, model: &str) -> Result<(), String> {
    control(handle, json!({ "subtype": "set_model", "model": model }))
}

// Nothing in the app calls these two yet: they are the rest of the control requests Harness sends by hand.
#[allow(dead_code)]
pub fn set_permission_mode(handle: &str, mode: &str) -> Result<(), String> {
    control(handle, json!({ "subtype": "set_permission_mode", "mode": mode }))
}

/// Stops background task `task_id` (a `task_notification`'s `task_id`).
#[allow(dead_code)]
pub fn stop_task(handle: &str, task_id: &str) -> Result<(), String> {
    control(handle, json!({ "subtype": "stop_task", "task_id": task_id }))
}

/// A `can_use_tool` request Claude waits on: a permission, or an AskUserQuestion.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: String,
    pub tool: String,
    pub input: Value,
}

/// One line of the outbox: a message the crate knows, or the raw JSON of one it does not.
#[derive(Debug)]
pub enum Message {
    // Read by the tests only so far: the log reads the transcript Claude Code writes for these.
    #[cfg_attr(not(test), allow(dead_code))]
    Known(Box<ClaudeOutput>),
    Unknown(Value),
}

#[derive(Debug)]
pub struct Outbox {
    pub messages: Vec<Message>,
    /// Requests neither answered (`answered`), withdrawn nor non-blocking, oldest first.
    pub requests: Vec<Request>,
    /// Where the next read starts: at the oldest open request, so it is found again, or after the last whole line.
    pub offset: u64,
}

/// Reads `bytes`, the outbox from byte `base` on. A last line without its line break is still being written, and is
/// left for the next read.
pub fn read(bytes: &[u8], base: u64, answered: &HashSet<String>) -> Outbox {
    let mut out = Outbox { messages: vec![], requests: vec![], offset: base };
    let mut open: Vec<(u64, Request)> = vec![];
    let mut at = 0;
    while let Some(n) = bytes[at..].iter().position(|b| *b == b'\n') {
        let start = base + at as u64;
        let text = String::from_utf8_lossy(&bytes[at..at + n]).into_owned();
        at += n + 1;
        out.offset = base + at as u64;
        if text.trim().is_empty() {
            continue;
        }
        match ClaudeOutput::parse_json(&text) {
            Ok(m) => {
                match &m {
                    ClaudeOutput::ControlRequest(ControlRequest { request_id, request: ControlRequestPayload::CanUseTool(r) }) if r.non_blocking != Some(true) => {
                        open.push((start, Request { id: request_id.clone(), tool: r.tool_name.clone(), input: r.input.clone() }));
                    }
                    ClaudeOutput::ControlCancelRequest(c) => open.retain(|(_, r)| r.id != c.request_id),
                    _ => {}
                }
                out.messages.push(Message::Known(Box::new(m)));
            }
            Err(e) => out.messages.push(Message::Unknown(e.raw_json.unwrap_or(Value::String(text)))),
        }
    }
    open.retain(|(_, r)| !answered.contains(&r.id));
    if let Some((start, _)) = open.first() {
        out.offset = *start;
    }
    out.requests = open.into_iter().map(|(_, r)| r).collect();
    out
}

/// What the reader thread (`watch`) has read of an agent's outbox: how far, each message Harness does not know, kept
/// raw for the session log, and the session id the newest message gives.
#[derive(Default)]
struct Tail {
    offset: u64,
    unknown: Vec<Value>,
    session: Option<String>,
}

static TAILS: LazyLock<Mutex<HashMap<String, Tail>>> = LazyLock::new(Default::default);

/// Starts the thread that reads every agent's outbox as it grows, twice a second. Each message is taken on its own:
/// a turn nobody asked for, or several results for one message sent, reads like any other.
pub fn watch() {
    std::thread::spawn(|| loop {
        let names = ROOT.get().and_then(|r| std::fs::read_dir(r).ok()).into_iter().flatten().flatten();
        for name in names.filter_map(|e| e.file_name().into_string().ok()) {
            tail(&format!("{PREFIX}{name}"));
        }
        std::thread::sleep(Duration::from_millis(500));
    });
}

/// Reads what agent `handle`'s outbox gained since the last call, up to its last whole line.
fn tail(handle: &str) {
    let Ok(path) = outbox(handle) else { return };
    let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let mut tails = TAILS.lock().unwrap_or_else(|e| e.into_inner());
    let t = tails.entry(handle.to_string()).or_default();
    if len < t.offset {
        // The folder was made afresh.
        *t = Tail::default();
    }
    if len == t.offset {
        return;
    }
    let mut bytes = vec![];
    let Ok(mut f) = std::fs::File::open(&path) else { return };
    if f.seek(SeekFrom::Start(t.offset)).and_then(|_| f.read_to_end(&mut bytes)).is_err() {
        return;
    }
    let Some(end) = bytes.iter().rposition(|b| *b == b'\n') else { return };
    let mut limits = None;
    for m in read(&bytes[..=end], t.offset, &HashSet::new()).messages {
        match m {
            Message::Known(m) => {
                if let Some(id) = m.session_id() {
                    t.session = Some(id.to_string());
                }
                if m.is_rate_limit_event() {
                    limits = serde_json::to_value(&m).ok().and_then(|v| crate::usage::from_rate_limit_event(&v)).or(limits);
                }
                // `claude -p` never runs the status line that records the context window's size in a terminal; each
                // result gives it per model.
                // shortcut: the largest is taken as the main model's; a subagent on a model with a larger window would overstate it.
                if let (ClaudeOutput::Result(r), Some(dir)) = (m.as_ref(), USAGE.get()) {
                    if let Some(size) = r.model_usage.iter().flat_map(|u| u.values()).map(|u| u.context_window).max() {
                        crate::usage::record_context_window(dir, &r.session_id, size);
                    }
                }
            }
            // An event the crate cannot read, a field of a newer Claude Code for one, still carries the windows.
            Message::Unknown(v) => {
                limits = crate::usage::from_rate_limit_event(&v).or(limits);
                t.unknown.push(v);
            }
        }
    }
    t.offset += end as u64 + 1;
    record_usage(handle, limits);
}

/// Writes the account's usage from the last `rate_limit_event` of a read: `claude -p` never runs the status line that
/// writes it in a terminal. The first read after the app starts reads the whole outbox, so an event whose five-hour
/// window has reset already is old and left out, not to overwrite newer numbers another agent on the account wrote.
/// A DeepSeek agent writes none: DeepSeek has no Claude usage windows.
// shortcut: an old event whose window has not reset yet still overwrites until the next request; compare with the file if that shows.
fn record_usage(handle: &str, limits: Option<(Option<Value>, Option<Value>)>) {
    let (Some((five, seven)), Some(dir), Some(account)) = (limits, USAGE.get(), account(handle)) else { return };
    if kind(handle) == Kind::DeepSeek {
        return;
    }
    let ended = five.as_ref().and_then(|w| w["resets_at"].as_u64()).is_some_and(|t| t <= crate::usage::now());
    if !ended {
        crate::usage::record(dir, account.trim(), five, seven);
    }
}

/// The messages of agent `handle`'s outbox that Harness does not know, raw, for the session log.
pub fn unknown(handle: &str) -> Vec<Value> {
    TAILS.lock().unwrap_or_else(|e| e.into_inner()).get(handle).map(|t| t.unknown.clone()).unwrap_or_default()
}

/// The session agent `handle` runs, from its outbox.
pub fn session_id(handle: &str) -> Option<String> {
    tail(handle);
    TAILS.lock().unwrap_or_else(|e| e.into_inner()).get(handle).and_then(|t| t.session.clone())
}

/// The open requests of agent `handle`, reading its outbox from the saved offset and saving the new one.
pub fn pending(c: &Connection, handle: &str) -> Result<Vec<Request>, String> {
    let (offset, answered) = crate::db::agent_state(c, handle)?;
    let mut f = match std::fs::File::open(outbox(handle)?) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = vec![];
    f.seek(SeekFrom::Start(offset)).and_then(|_| f.read_to_end(&mut bytes)).map_err(|e| e.to_string())?;
    let out = read(&bytes, offset, &answered);
    if out.offset != offset {
        crate::db::set_agent_offset(c, handle, out.offset)?;
    }
    Ok(out.requests)
}

/// Starts agent `handle`'s record afresh after a (re)start: no answered requests, and reading from the outbox's end,
/// as a request of an earlier process can no longer be answered.
pub fn reset(c: &Connection, handle: &str) -> Result<(), String> {
    let len = std::fs::metadata(outbox(handle)?).map(|m| m.len()).unwrap_or(0);
    crate::db::reset_agent(c, handle, len)
}

/// Whether the outbox's last message is a `result`: false when a turn was cut off mid-way.
// shortcut: reads the whole outbox, once per restart; read its tail if outboxes grow large.
pub fn ended(handle: &str) -> bool {
    let Ok(bytes) = outbox(handle).and_then(|p| std::fs::read(p).map_err(|e| e.to_string())) else { return true };
    let last = bytes.split(|b| *b == b'\n').rev().find(|l| !l.iter().all(u8::is_ascii_whitespace));
    last.and_then(|l| serde_json::from_slice::<Value>(l).ok()).is_none_or(|v| v["type"] == "result")
}

/// The last lines of the agent's output and errors, or an error once it has ended; `queue::watch_start` reads them
/// for a model that cannot be used, as it reads a terminal's screen.
pub fn screen_lines(handle: &str) -> Result<Vec<String>, String> {
    if !alive(handle) {
        return Err("This agent is no longer running.".into());
    }
    let dir = dir(handle)?;
    let tail = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default().lines().rev().take(20).map(String::from).collect::<Vec<_>>();
    Ok([tail("stderr.log"), tail("outbox.jsonl")].concat())
}

/// The `control_response` that answers request `r`: for AskUserQuestion the answers (`picks` from 1, a pick past the
/// last choice meaning `text`), each keyed by its question's text, multiple picks joined with ", "; for a permission,
/// pick 1 allows the tool as asked and any other denies it.
pub fn answer_input(r: &Request, answers: &[crate::tmux::Answer]) -> Result<ClaudeInput, String> {
    let req = ToolPermissionRequest {
        tool_name: r.tool.clone(),
        input: r.input.clone(),
        permission_suggestions: vec![],
        blocked_path: None,
        decision_reason: None,
        tool_use_id: None,
        non_blocking: None,
    };
    let first = answers.first().ok_or("Pick an answer.")?;
    if r.tool != "AskUserQuestion" {
        return Ok(ClaudeInput::ControlResponse(match first.picks.first() {
            Some(1) => req.allow(&r.id),
            _ => req.deny("The user said no.", &r.id),
        }));
    }
    let questions = r.input["questions"].as_array().ok_or("The question has no questions.")?;
    if answers.len() != questions.len() {
        return Err("Pick an answer for every question.".into());
    }
    let mut by_index = std::collections::HashMap::new();
    for (i, (q, a)) in questions.iter().zip(answers).enumerate() {
        let labels: Vec<&str> = q["options"].as_array().into_iter().flatten().filter_map(|o| o["label"].as_str()).collect();
        let picked = a
            .picks
            .iter()
            .map(|n| match (labels.get(usize::from(*n).wrapping_sub(1)), a.text.as_deref().map(str::trim)) {
                (Some(l), _) => Ok(*l),
                (None, Some(t)) if !t.is_empty() => Ok(t),
                _ => Err("Pick an answer for every question.".to_string()),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if picked.is_empty() {
            return Err("Pick an answer for every question.".into());
        }
        by_index.insert(i, picked.join(", "));
    }
    req.answer_questions(&by_index, &r.id).map(ClaudeInput::ControlResponse).map_err(|e| e.to_string())
}

/// The question the page shows for agent `handle`, None when it waits on nothing: its oldest open request, the one
/// `answer` answers. Claude can make several AskUserQuestion calls in one turn, each a request of its own, and the
/// transcript's newest would be sent answers meant for this one.
pub fn waiting(c: &Connection, handle: &str) -> Result<Option<crate::sessions::Asked>, String> {
    Ok(pending(c, handle)?.first().map(asked))
}

/// Answers agent `handle`'s oldest open request with `answers` (see `answer_input`) and records it as answered.
// shortcut: answers the oldest open request, which is the one the page shows (`waiting`); send its id from the page
// if the page ever shows them all at once.
pub fn answer(c: &Connection, handle: &str, answers: &[crate::tmux::Answer]) -> Result<(), String> {
    let r = pending(c, handle)?.into_iter().next().ok_or("The question is no longer open.")?;
    write(handle, &answer_input(&r, answers)?)?;
    crate::db::agent_answered(c, handle, &r.id)
}

/// The oldest open request as a question for the page: AskUserQuestion's own questions, or for a permission one
/// question with Yes and No, answered like a terminal dialog (`screen`).
pub fn asked(r: &Request) -> crate::sessions::Asked {
    use crate::sessions::{Ask, Asked, Choice};
    if r.tool == "AskUserQuestion" {
        if let Ok(questions) = serde_json::from_value::<Vec<Ask>>(r.input["questions"].clone()) {
            return Asked { time: String::new(), questions, screen: false };
        }
    }
    let summary = ["command", "file_path", "url", "pattern", "description"].iter().find_map(|k| r.input[*k].as_str()).map_or_else(|| r.input.to_string(), String::from);
    let choice = |l: &str| Choice { label: l.into(), description: String::new() };
    let ask = Ask { question: format!("Claude wants to use {}: {summary}", r.tool), header: "Permission".into(), options: vec![choice("Yes"), choice("No")], multi_select: false };
    Asked { time: String::new(), questions: vec![ask], screen: true }
}

#[cfg(test)]
mod tests;
