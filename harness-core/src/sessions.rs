//! Claude Code sessions on this computer that have Remote Control turned on, or that the app started. No Tauri.
//!
//! shortcut: reads Claude Code's own `~/.claude/sessions/<pid>.json` records, an
//! undocumented format; replace when Claude Code offers a supported way to list them.
//! shortcut: transcripts come from Claude Code's private `projects/` files, and agent panes from its `teams/` files;
//! replace together with the session records.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub pid: u32,
    /// Present only while Remote Control is on for the session; a cloud session has none.
    pub bridge_session_id: Option<String>,
    pub name: Option<String>,
    pub cwd: String,
    pub session_id: Option<String>,
    /// `<tmux session name>:@<window>.%<pane>`, present when Claude Code runs inside tmux.
    #[serde(skip_serializing)]
    tmux: Option<String>,
    /// The tmux session name from `tmux`, which the terminal pane attaches to.
    #[serde(skip_deserializing)]
    pub tmux_session: Option<String>,
    /// The `%<pane>` id from `tmux`: Claude Code's own pane, where text for it is typed.
    #[serde(skip_deserializing)]
    pub tmux_pane: Option<String>,
    #[serde(skip_deserializing)]
    pub working: bool,
    /// Waiting on the user: an unanswered AskUserQuestion, or an idle reply ending in a question.
    #[serde(skip_deserializing)]
    pub asking: bool,
    /// While `asking`: the AskUserQuestion's first question, else the last line of the reply. Not sent to the page.
    #[serde(skip)]
    pub question: Option<String>,
    #[serde(skip_deserializing)]
    pub asked: Option<Asked>,
    /// Why it has stopped until the user acts: a question or prompt waiting (`asking`), or a turn that failed
    /// (`blocked_reason`). None while it works or has simply finished.
    #[serde(skip_deserializing)]
    pub blocked: Option<String>,
    #[serde(skip_deserializing)]
    fable: bool,
    #[serde(skip_deserializing)]
    cold: Option<Cold>,
    /// The addresses of what it left running in the background for the user to look at (`harness preview`).
    #[serde(skip_deserializing)]
    pub previews: Vec<String>,
}

/// An unanswered AskUserQuestion: its record's `timestamp` and its questions, for the page to show and answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub time: String,
    pub questions: Vec<Ask>,
    /// A dialog Claude Code draws in its terminal (see `on_screen`), not an AskUserQuestion; its `time` is empty.
    #[serde(default)]
    pub screen: bool,
}

/// One question of an AskUserQuestion call, as Claude Code's tool input holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub question: String,
    #[serde(default)]
    pub header: String,
    #[serde(default)]
    pub options: Vec<Choice>,
    #[serde(default)]
    pub multi_select: bool,
}

impl Ask {
    /// The questions in a JSON array, skipping blank ones. A plain string, as the triager wrote questions before they
    /// had options, is a question with none: the page offers only a field for the answer.
    pub fn list(v: &Value) -> Vec<Ask> {
        let ask = |q: &Value| match q {
            Value::String(s) => Some(Ask { question: s.clone(), header: String::new(), options: Vec::new(), multi_select: false }),
            q => serde_json::from_value::<Ask>(q.clone()).ok(),
        };
        v.as_array().into_iter().flatten().filter_map(ask).filter(|a| !a.question.trim().is_empty()).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    #[serde(default)]
    pub description: String,
}

/// Set when a conversation has been idle past its prompt cache's life with a context above `COLD_TOKENS`: the next
/// message re-sends the whole context at the price of writing the cache again.
#[derive(Debug, Serialize)]
pub struct Cold {
    minutes: u64,
    tokens: u64,
}

/// How long Claude Code's prompt cache lasts.
const CACHE_LIFE: Duration = Duration::from_secs(60 * 60);
/// A context above this many tokens is costly enough to re-send that the page warns before sending.
const COLD_TOKENS: u64 = 100_000;

/// How long a transcript can go unwritten before its session shows as idle.
// shortcut: a tool running longer than this with no transcript writes shows as idle
// until the transcript is written again; upgrade if Claude Code ever records a stop or heartbeat.
const STALE: Duration = Duration::from_secs(15 * 60);

/// Running sessions with Remote Control on, and the app's cloud sessions (`claude --teleport` runs
/// without Remote Control), read from `claude` (the `~/.claude` directory); `usage` is the folder of usage.rs, where
/// failed turns are recorded. A missing or unreadable directory gives none.
pub fn list(claude: &Path, usage: &Path) -> Vec<Session> {
    let Ok(entries) = std::fs::read_dir(claude.join("sessions")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice::<Session>(&std::fs::read(e.path()).ok()?).ok())
        .filter(is_project_session)
        .map(|mut s| {
            fill_session(&mut s, claude, usage);
            s
        })
        .collect()
}

/// Whether `s` is a running project session: Remote Control on or a Harness cloud session, and not the assistant.
fn is_project_session(s: &Session) -> bool {
    // `<tmux::PREFIX>cloud-` is the prefix `tmux::start_cloud` gives a cloud session's tmux session.
    let harness = |prefix: &str| s.tmux.as_deref().is_some_and(|t| t.starts_with(prefix));
    // The assistant is never a project's session, even with Remote Control on.
    let assistant = s.tmux.as_deref().is_some_and(|t| t.split(':').next() == Some(crate::tmux::ASSISTANT));
    (s.bridge_session_id.is_some() || harness(&format!("{}cloud-", crate::tmux::PREFIX))) && !assistant && is_running(s.pid)
}

/// Fills in `s`'s tmux names, its state from its transcript and any question on screen.
fn fill_session(s: &mut Session, claude: &Path, usage: &Path) {
    s.tmux_session = s.tmux.as_deref().and_then(|t| t.split(':').next()).map(String::from);
    s.tmux_pane = s.tmux.as_deref().and_then(|t| t.rsplit('.').next()).filter(|p| p.starts_with('%')).map(String::from);
    if let Some(id) = &s.session_id {
        let dir = project_dir(claude, id);
        let (model, working, asking, question, asked, cold, _, previews) =
            dir.as_deref().and_then(|d| read_transcript(d, id)).unwrap_or_default();
        s.cold = cold;
        s.previews = previews;
        s.working = working;
        s.asking = asking;
        s.question = question;
        s.asked = asked;
        s.fable = is_fable(model.as_deref());
    }
    add_questions_on_screen(s);
    // Harness never moves these sessions to another account, so a usage limit stops them as any other failure does.
    let stop = s.session_id.as_deref().zip(s.session_id.as_deref().and_then(|id| project_dir(claude, id)));
    let stop = stop.and_then(|(id, dir)| crate::usage::stop_failure(usage, &dir, id));
    s.blocked = blocked_reason(s.asking, stop.as_deref(), false, false);
}

/// Why an agent has stopped until the user acts, for the page's pulsing red mark: it is `asking` (a question, a dialog,
/// a permission prompt or a secret request waits for the user), its last turn failed with error type `stop`
/// (`usage::stop_failure`), or it is a queue worker whose turn ended with no report written (`stopped`, see
/// `usage::turn_ended`). A usage-limit stop is not, while `moves` (Harness can move it to an account with usage left,
/// see queue.rs `moves_off_limit`).
pub fn blocked_reason(asking: bool, stop: Option<&str>, moves: bool, stopped: bool) -> Option<String> {
    if asking {
        return Some("Waiting for your answer".into());
    }
    match stop {
        Some("rate_limit") if moves => None,
        Some("rate_limit") => Some("Stopped at its usage limit".into()),
        Some(error) => Some(format!("Stopped by an error ({})", error.replace('_', " "))),
        None if stopped => Some("Stopped without a report".into()),
        None => None,
    }
}

/// Whether the transcript at `path` holds a prompt or a reply written after `at` (Unix seconds): the session went on.
/// Claude Code's own notices, such as the usage-limit message, do not count.
pub fn active_since(path: &Path, at: f64) -> bool {
    read_tail(path).into_iter().flatten().any(|v| {
        let synthetic = v["message"]["model"].as_str().is_some_and(|m| m.starts_with('<')) || v["isApiErrorMessage"] == true;
        (v["type"] == "assistant" || v["type"] == "user")
            && !synthetic
            && v["timestamp"].as_str().and_then(unix_secs).is_some_and(|t| t > at)
    })
}

/// Whether the newest prompt in the transcript at `path` is one the user typed, not one Harness wrote (the brief, a
/// nudge or a checks-failed message, which start with `tmux::HORSE`). Tool results and system reminders are not prompts.
pub fn user_prompted_last(path: &Path) -> bool {
    let lines = read_back(path, |lines| lines.iter().any(|v| prompt_by_harness(v).is_some())).unwrap_or_default();
    lines.iter().rev().find_map(prompt_by_harness) == Some(false)
}

/// Whether the newest prompt in record `v` was written by Harness; None when it holds no prompt.
fn prompt_by_harness(v: &Value) -> Option<bool> {
    log_lines(v, &HashMap::new()).into_iter().rev().find_map(|e| match e.kind {
        Kind::Message { auto, .. } => Some(auto),
        _ => None,
    })
}

/// The question the session's pane shows, where the transcript has none.
fn add_questions_on_screen(s: &mut Session) {
    if s.asked.is_none() {
        if let Some(q) = on_screen(s.tmux_pane.as_deref()) {
            (s.asking, s.question, s.asked) = (true, Some(q.questions[0].question.clone()), Some(q));
        }
    }
}

/// The assistant's Claude Code session (see `tmux::assistant`), for its conversation page.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assistant {
    /// Its `%<pane>`, where messages are typed; the caller clears it while a prompt shows there.
    pub pane: Option<String>,
    /// For `transcript_log`; None until the first message has been written.
    transcript: Option<String>,
    working: bool,
}

impl Assistant {
    /// An assistant in `pane` that has no session yet.
    pub fn starting(pane: &str) -> Self {
        Assistant { pane: Some(pane.into()), transcript: None, working: false }
    }
}

/// The running assistant session, read from `claude` as `list` reads others; None while Claude Code is starting.
pub fn assistant(claude: &Path) -> Option<Assistant> {
    let entries = std::fs::read_dir(claude.join("sessions")).ok()?;
    let s = entries
        .flatten()
        .filter_map(|e| serde_json::from_slice::<Session>(&std::fs::read(e.path()).ok()?).ok())
        .find(|s| s.tmux.as_deref().is_some_and(|t| t.split(':').next() == Some(crate::tmux::ASSISTANT)) && is_running(s.pid))?;
    let pane = s.tmux.as_deref().and_then(|t| t.rsplit('.').next()).filter(|p| p.starts_with('%')).map(String::from);
    Some(assistant_in(claude, pane, s.session_id?))
}

/// The assistant running in `pane` (a tmux pane or an agent.rs handle) as session `id`.
pub fn assistant_in(claude: &Path, pane: Option<String>, id: String) -> Assistant {
    let dir = project_dir(claude, &id);
    let working = dir.as_deref().and_then(|d| read_transcript(d, &id)).is_some_and(|(_, working, ..)| working);
    Assistant { pane, transcript: dir.map(|_| id), working }
}

/// Whether `pane` is an agent's own tmux pane in a team under `claude` (never a team lead's).
pub fn is_agent_pane(claude: &Path, pane: &str) -> bool {
    let Ok(teams) = std::fs::read_dir(claude.join("teams")) else { return false };
    teams.flatten().filter_map(|e| read_json(&e.path().join("config.json"))).any(|c| {
        c["members"].as_array().is_some_and(|ms| ms.iter().any(|m| m["agentType"] != "team-lead" && m["tmuxPaneId"] == pane))
    })
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn is_recent(path: &Path, within: Duration) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < within)
}

fn is_fable(model: Option<&str>) -> bool {
    model.is_some_and(|m| m.to_lowercase().contains("fable"))
}

/// The `projects/` child holding this session's transcript.
fn project_dir(claude: &Path, id: &str) -> Option<PathBuf> {
    std::fs::read_dir(claude.join("projects"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.join(format!("{id}.jsonl")).is_file())
}

/// The JSON lines at the end of a transcript, oldest first: enough for 256 KiB of conversation lines under 64 KiB each.
/// Transcripts run to megabytes and are polled, so only the tail is read. Lines of 64 KiB or more (a pasted
/// image is saved as base64 in its record) do not count toward the 256 KiB, so they cannot push the records
/// before them out; nor do records other than the user's and the agent's turns, such as the summary and the
/// tool listings Claude Code writes when it compacts a conversation. The window doubles until it holds enough,
/// up to 16 MiB.
fn read_tail(path: &Path) -> Option<Vec<Value>> {
    read_back(path, |_| true)
}

/// As `read_tail`, with the window doubling further until `found` holds for its lines, up to the whole file or 16 MiB.
fn read_back(path: &Path, found: impl Fn(&[Value]) -> bool) -> Option<Vec<Value>> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut window = TAIL_BYTES as u64;
    loop {
        let start = len.saturating_sub(window);
        let tail = read_from(&mut file, start)?;
        let last = start == 0 || window >= MAX_WINDOW_BYTES;
        if let Some(lines) = parse_final_window(&tail, last, &found) {
            return Some(lines);
        }
        window *= 2;
    }
}

/// The bytes of conversation lines under `BIG_LINE_BYTES` that a tail window must hold before `read_back` parses it.
const TAIL_BYTES: usize = 256 * 1024;
/// A line this long or longer, such as a pasted image saved as base64, does not count toward `TAIL_BYTES`.
const BIG_LINE_BYTES: usize = 64 * 1024;
/// The widest window `read_back` reads.
const MAX_WINDOW_BYTES: u64 = 16 * 1024 * 1024;

/// The bytes of `file` from `start` to its end.
fn read_from(file: &mut std::fs::File, start: u64) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).ok()?;
    Some(tail)
}

/// The JSON lines of window `tail` when `read_back` can stop there: it is the `last` window, or it holds enough small
/// conversation lines and `found` holds for them.
fn parse_final_window(tail: &[u8], last: bool, found: impl Fn(&[Value]) -> bool) -> Option<Vec<Value>> {
    if !last && count_conversation_bytes(tail) < TAIL_BYTES {
        return None;
    }
    // The first line is usually cut off and fails to parse.
    let lines: Vec<Value> = String::from_utf8_lossy(tail).lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    (last || found(&lines)).then_some(lines)
}

/// The bytes of `tail` in lines under `BIG_LINE_BYTES` that are not kept beside the conversation (`is_aside`).
fn count_conversation_bytes(tail: &[u8]) -> usize {
    // Each line with its newline.
    tail.split(|&b| b == b'\n').filter(|l| l.len() < BIG_LINE_BYTES && !is_aside(l)).map(|l| l.len() + 1).sum()
}

/// The fields of a transcript record that say whether it is one of the conversation's turns.
#[derive(Deserialize)]
struct RecordHead {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(rename = "isCompactSummary", default)]
    compact_summary: bool,
}

/// Whether JSON `line` is a record Claude Code keeps beside the conversation: one typed other than user or assistant
/// (attachments, request copies, system notes), or a compaction's summary. The line cut off at a window's start
/// does not parse, so it counts, as a window could otherwise never hold its full size.
fn is_aside(line: &[u8]) -> bool {
    serde_json::from_slice::<RecordHead>(line)
        .is_ok_and(|r| r.compact_summary || r.kind.as_deref().is_some_and(|k| k != "user" && k != "assistant"))
}

/// What a session used, from its transcript and those in its `subagents` folder (`usage`).
#[derive(Default, Debug, PartialEq)]
pub struct Usage {
    /// The session's newest model.
    pub model: Option<String>,
    /// Input, output, cache-read and cache-write tokens.
    pub tokens: [u64; 4],
    /// Seconds mid-turn: from each prompt to the last answer before the next.
    pub agent_secs: f64,
    /// Calls by tool and, for Bash, by program (the command's first word after any `NAME=value`; empty for other tools).
    pub tools: BTreeMap<(String, String), i64>,
}

/// What session `id` in `dir` used, with the tokens and tool calls of its `subagents` transcripts; their time falls inside its turns.
pub fn usage(dir: &Path, id: &str) -> Usage {
    let mut u = Usage::default();
    let mut seen = HashSet::new();
    // `subagents` is Claude Code's folder for the agents a session starts with its Agent tool. Harness no longer shows
    // them, but older transcripts and sessions started outside Harness still have one, and their tokens count here.
    let agents = std::fs::read_dir(dir.join(id).join("subagents")).into_iter().flatten().flatten().map(|e| e.path());
    let logs = std::iter::once(dir.join(format!("{id}.jsonl"))).chain(agents.filter(|p| p.extension().is_some_and(|e| e == "jsonl")));
    for (n, log) in logs.enumerate() {
        let Ok(text) = std::fs::read_to_string(&log) else { continue };
        add_usage(&mut u, text.lines().filter_map(|l| serde_json::from_str(l).ok()), n == 0, &mut seen);
    }
    u
}

fn add_usage(u: &mut Usage, lines: impl Iterator<Item = Value>, main: bool, seen: &mut HashSet<String>) {
    let (mut start, mut last) = (None::<f64>, None::<f64>);
    for v in lines {
        let at = v["timestamp"].as_str().and_then(unix_secs);
        if is_answer(&v) {
            last = at.or(last);
            add_answer(u, &v, main, seen);
        }
        if main && is_prompt(&v) {
            u.agent_secs += time_turn(start, last);
            (start, last) = (at, None);
        }
    }
    u.agent_secs += time_turn(start, last);
}

/// Whether record `v` is an answer from a real model, not a notice Claude Code writes as model `<synthetic>`.
fn is_answer(v: &Value) -> bool {
    v["type"] == "assistant" && !v["message"]["model"].as_str().is_some_and(|m| m.starts_with('<'))
}

/// Adds answer `v`'s tokens, model (for the `main` transcript) and tool calls to `u`, counting what `seen` holds once.
fn add_answer(u: &mut Usage, v: &Value, main: bool, seen: &mut HashSet<String>) {
    let m = &v["message"];
    // Claude Code writes each content block of one answer as its own record, each with the answer's usage.
    if m["usage"].is_object() && seen.insert(format!("{}/{}", m["id"].as_str().unwrap_or_default(), v["requestId"].as_str().unwrap_or_default())) {
        add_tokens(&mut u.tokens, &m["usage"]);
    }
    if main && v["isSidechain"] != true {
        u.model = m["model"].as_str().map(String::from).or(u.model.take());
    }
    add_tool_calls(&mut u.tools, &m["content"], seen);
}

/// Adds an answer's `usage` to the input, output, cache-read and cache-write `tokens`.
fn add_tokens(tokens: &mut [u64; 4], usage: &Value) {
    for (t, k) in tokens.iter_mut().zip(["input_tokens", "output_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"]) {
        *t += usage[k].as_u64().unwrap_or(0);
    }
}

/// Adds the tool calls in an answer's `content` to `tools`, by tool and program, counting each call `seen` holds once.
fn add_tool_calls(tools: &mut BTreeMap<(String, String), i64>, content: &Value, seen: &mut HashSet<String>) {
    for b in content.as_array().into_iter().flatten().filter(|b| b["type"] == "tool_use") {
        if !seen.insert(b["id"].as_str().unwrap_or_default().to_string()) {
            continue;
        }
        *tools.entry((b["name"].as_str().unwrap_or_default().to_string(), name_bash_program(b).to_string())).or_default() += 1;
    }
}

/// The program a Bash call `b` runs: its command's first word after any `NAME=value`; empty for other tools.
fn name_bash_program(b: &Value) -> &str {
    if b["name"] != "Bash" {
        return "";
    }
    b["input"]["command"].as_str().and_then(|c| c.split_whitespace().find(|w| !w.contains('='))).unwrap_or_default()
}

/// Whether record `v` is a prompt typed in the main conversation, not a tool result or Claude Code's own text.
fn is_prompt(v: &Value) -> bool {
    let content = &v["message"]["content"];
    v["type"] == "user"
        && v["isMeta"] != true
        && v["isSidechain"] != true
        && (content.as_str().is_some_and(|c| !c.starts_with('<')) || content.as_array().is_some_and(|b| b.iter().any(|b| b["type"] == "text")))
}

/// The seconds of a turn from its prompt at `start` to its last answer at `last`; none before the first prompt or with no answer.
fn time_turn(start: Option<f64>, last: Option<f64>) -> f64 {
    start.zip(last).map_or(0.0, |(s, l)| (l - s).max(0.0))
}

/// The unix time of a UTC time such as `2026-12-06T12:34:56.789Z`, by Howard Hinnant's `days_from_civil`.
pub fn unix_secs(t: &str) -> Option<f64> {
    let num = |r: std::ops::Range<usize>| t.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let secs: f64 = t.get(17..)?.trim_end_matches('Z').parse().ok()?;
    Some(((era * 146_097 + doe - 719_468) * 86_400 + num(11..13)? * 3600 + num(14..16)? * 60) as f64 + secs)
}

/// The newest tool call in a transcript, as its name and argument cut to `max` characters; the queue's triager step.
pub fn last_tool(path: &Path, max: usize) -> Option<String> {
    let lines = read_tail(path)?;
    let call = lines.iter().rev().find_map(|v| {
        log_lines(v, &HashMap::new()).into_iter().rev().find_map(|e| match e.kind {
            Kind::Tool { name, arg, .. } => Some(format!("{name} {arg}").trim().to_string()),
            _ => None,
        })
    })?;
    Some(match call.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &call[..i]),
        None => call,
    })
}

/// What a queue worker or conversation is doing now, for the grey line under its name: its newest tool call, by the
/// call's `description` (Bash and Agent calls may carry a short "Rebase the branch"), else a phrase from the tool and its
/// argument (`call_phrase`), cut to `max` characters. None before its first tool call, or with no transcript yet.
/// Claude Code writes request records and attachments between calls, so the call may lie before the usual tail.
pub fn last_intent(path: &Path, max: usize) -> Option<String> {
    intent_of(&read_back(path, |lines| intent_of(lines, max).is_some())?, max)
}

fn intent_of(lines: &[Value], max: usize) -> Option<String> {
    let call = lines
        .iter()
        .rev()
        .filter(|v| v["type"] == "assistant" && v["isSidechain"] != true)
        .flat_map(|v| v["message"]["content"].as_array().into_iter().flatten().rev())
        .find(|b| b["type"] == "tool_use")?;
    let input = &call["input"];
    let text = match input["description"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
        Some(d) => d.to_string(),
        None => call_phrase(call["name"].as_str().unwrap_or_default(), input),
    };
    Some(match text.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text,
    })
}

/// What a tool call with no `description` does, in a few words: "Reading diff.tsx", "Running /deklonk".
fn call_phrase(name: &str, input: &Value) -> String {
    if let Some((_, phrase)) = FIXED_PHRASES.iter().find(|(tool, _)| *tool == name) {
        return phrase.to_string();
    }
    let Some(phrase) = ARGUMENT_PHRASES.iter().find(|p| p.tools.contains(&name)) else {
        return format!("Using {}", name.rsplit("__").next().unwrap_or(name).replace('_', " "));
    };
    let what = (phrase.show)(input[phrase.key].as_str().map(str::trim).unwrap_or_default());
    if what.is_empty() { phrase.otherwise.to_string() } else { format!("{} {what}", phrase.verb) }
}

/// The phrases of tools whose argument `call_phrase` does not show.
const FIXED_PHRASES: [(&str, &str); 4] = [
    ("Agent", "Starting an agent"),
    ("Task", "Starting an agent"),
    ("AskUserQuestion", "Asking a question"),
    ("TodoWrite", "Updating its to-do list"),
];

/// How `call_phrase` words a call to one of `tools`: `verb` and what `show` makes of its `key` argument, or
/// `otherwise` when that is empty.
struct ArgumentPhrase {
    tools: &'static [&'static str],
    key: &'static str,
    show: fn(&str) -> String,
    verb: &'static str,
    otherwise: &'static str,
}

const ARGUMENT_PHRASES: [ArgumentPhrase; 10] = [
    ArgumentPhrase { tools: &["Bash"], key: "command", show: program, verb: "Running", otherwise: "Running a command" },
    ArgumentPhrase { tools: &["Read"], key: "file_path", show: name_file, verb: "Reading", otherwise: "Reading a file" },
    ArgumentPhrase { tools: &["Edit", "MultiEdit"], key: "file_path", show: name_file, verb: "Editing", otherwise: "Editing a file" },
    ArgumentPhrase { tools: &["NotebookEdit"], key: "notebook_path", show: name_file, verb: "Editing", otherwise: "Editing a notebook" },
    ArgumentPhrase { tools: &["Write"], key: "file_path", show: name_file, verb: "Writing", otherwise: "Writing a file" },
    ArgumentPhrase { tools: &["Grep"], key: "pattern", show: str::to_string, verb: "Searching for", otherwise: "Searching the code" },
    ArgumentPhrase { tools: &["Glob"], key: "pattern", show: str::to_string, verb: "Finding", otherwise: "Finding files" },
    ArgumentPhrase { tools: &["Skill"], key: "skill", show: name_skill, verb: "Running", otherwise: "Running a skill" },
    ArgumentPhrase { tools: &["WebSearch"], key: "query", show: str::to_string, verb: "Searching the web for", otherwise: "Searching the web" },
    ArgumentPhrase { tools: &["WebFetch"], key: "url", show: name_host, verb: "Reading", otherwise: "Reading a web page" },
];

/// The file name at the end of `path`; empty when it has none.
fn name_file(path: &str) -> String {
    Path::new(path).file_name().and_then(|f| f.to_str()).unwrap_or_default().to_string()
}

/// A skill as its slash command, `/deklonk`; empty for an empty name.
fn name_skill(skill: &str) -> String {
    Some(skill.trim_start_matches('/')).filter(|s| !s.is_empty()).map(|s| format!("/{s}")).unwrap_or_default()
}

/// The host of `url`; empty when it has none.
fn name_host(url: &str) -> String {
    url.split('/').nth(2).unwrap_or_default().to_string()
}

/// A shell command's program and subcommand ("cargo test", "git rebase"), from the first part of its first line that
/// is not a `cd`, past any `NAME=value` settings; empty for an empty command.
fn program(command: &str) -> String {
    let line = command.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    let part = line.split(['&', ';', '|']).map(str::trim).find(|p| !p.is_empty() && p.split_whitespace().next() != Some("cd")).unwrap_or_default();
    let setting = |w: &&str| w.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    let mut words = part.split_whitespace().skip_while(setting).map(|w| w.trim_matches(['\'', '"']));
    let Some(first) = words.next() else { return String::new() };
    let first = first.rsplit('/').next().unwrap_or(first);
    match words.next().filter(|w| w.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && w.chars().all(|c| c.is_ascii_lowercase() || c == '-')) {
        Some(sub) => format!("{first} {sub}"),
        None => first.to_string(),
    }
}

/// Whether the session `id` in `dir` is mid-turn, whether its last turn asks the user something, its unanswered
/// AskUserQuestion, the tokens its context holds and the addresses of its previews (see `BackgroundTasks`); false,
/// false, None, None and none with no transcript.
pub fn turn(dir: &Path, id: &str) -> (bool, bool, Option<Asked>, Option<u64>, Vec<String>) {
    read_transcript(dir, id).map_or((false, false, None, None, Vec::new()), |(_, working, asking, _, asked, _, tokens, previews)| {
        (working, asking, asked, tokens, previews)
    })
}

/// Whether the session `id` in `dir` is mid-turn, as `turn` says; true when its transcript cannot be read.
pub fn in_turn(dir: &Path, id: &str) -> bool {
    read_transcript(dir, id).is_none_or(|(_, working, ..)| working)
}

/// Where Claude Code keeps the transcripts of conversations run in `folder`: a folder named by its path with each
/// character other than a letter or digit as `-`.
pub fn records_dir(claude: &Path, folder: &str) -> PathBuf {
    claude.join("projects").join(folder.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>())
}

/// Where session `id`'s transcript is: in `folder`'s `records_dir`, else in whichever `projects/` child holds it (a session
/// started in a folder its project no longer lists first), else `folder`'s, where a session not yet written will be.
pub fn session_dir(claude: &Path, folder: &str, id: &str) -> PathBuf {
    let main = records_dir(claude, folder);
    if main.join(format!("{id}.jsonl")).is_file() {
        return main;
    }
    project_dir(claude, id).unwrap_or(main)
}

/// One piece of an agent's log, keyed by its transcript record so a refresh keeps it stable.
#[derive(Serialize)]
pub struct Entry {
    key: String,
    /// The record's ISO 8601 time.
    time: Option<String>,
    #[serde(flatten)]
    kind: Kind,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Kind {
    /// The agent's task: the first message of its transcript.
    Task {
        text: String,
        /// Harness wrote it (it started with `tmux::HORSE`, left out of `text`), not the user.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        auto: bool,
    },
    /// A prompt.
    Message {
        text: String,
        /// As on `Task`.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        auto: bool,
    },
    /// The agent's own text, in markdown.
    Text { text: String },
    /// `diff`: an Edit's or Write's change, as hunks of lines starting `+`, `-` or a space.
    Tool {
        name: String,
        arg: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        diff: Option<Value>,
        /// What the call returned, cut short, on the log's last call only; shown only for a research agent.
        #[serde(skip_serializing_if = "Option::is_none")]
        result: Option<String>,
    },
    /// An AskUserQuestion that has been answered; an unanswered one is shown by the page's question card instead.
    Answered { questions: Vec<Answered> },
    /// Claude Code's "[Request interrupted by user…]" line: the user stopped the agent's turn.
    Interrupted,
    /// Claude Code compacted the conversation here: the agent goes on from a summary of the turns above.
    Compacted,
}

impl Entry {
    /// The entry as plain text, for what the chat's Claude reads (chat.rs): who said what, and each tool call's name
    /// and argument. None for the markers (interrupted, compacted).
    fn plain(&self) -> Option<String> {
        match &self.kind {
            Kind::Task { text, auto } | Kind::Message { text, auto } => Some(format!("{}: {text}", if *auto { "Harness" } else { "User" })),
            Kind::Text { text } => Some(format!("Claude: {text}")),
            Kind::Tool { name, arg, .. } => Some(format!("Tool: {name} {arg}")),
            Kind::Answered { questions } => {
                Some(questions.iter().map(|q| format!("Asked: {}\nAnswer: {}", q.question, q.answer)).collect::<Vec<_>>().join("\n"))
            }
            Kind::Interrupted | Kind::Compacted => None,
        }
    }
}

/// A log as (time, plain text) pairs, leaving out the markers and the entries with no time.
pub fn plain_log(log: &[Entry]) -> Vec<(String, String)> {
    log.iter().filter_map(|e| Some((e.time.clone()?, e.plain()?))).collect()
}

/// One question of an answered AskUserQuestion and the answer chosen.
#[derive(Serialize)]
struct Answered {
    header: String,
    question: String,
    answer: String,
}

/// Log entries for messages Claude Code sent that Harness has no reading for, each shown as its raw JSON.
pub fn raw_entries(values: &[Value]) -> Vec<Entry> {
    values
        .iter()
        .enumerate()
        .map(|(i, v)| Entry { key: format!("raw-{i}"), time: None, kind: Kind::Text { text: format!("```json\n{}\n```", serde_json::to_string_pretty(v).unwrap_or_default()) } })
        .collect()
}

/// Which part of a transcript `transcript_log` reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cursor {
    /// The last `PAGE_MESSAGES` messages, for a log being opened.
    Open,
    /// The `PAGE_MESSAGES` messages before this byte offset, a page's `start`: scrolling up.
    Before(u64),
    /// The whole lines written from this byte offset, a page's `end`, on: the once-a-second refresh.
    After(u64),
}

/// One read of an agent's log: its entries and the byte offsets of the slice of the transcript they come from.
/// `start` 0 is the start of the transcript; `end` is where the next refresh reads on from.
#[derive(Default, Serialize)]
pub struct LogPage {
    pub entries: Vec<Entry>,
    pub start: u64,
    pub end: u64,
}

/// The messages a page of the log holds: what the user, the agent or Harness wrote. Tool calls do not count; those
/// made between the messages come with them.
const PAGE_MESSAGES: usize = 30;

/// What an agent was asked, what it said and the tools it called, from the slice of the transcript at
/// `<session's projects/ child>/<transcript>.jsonl` that `cursor` picks. A tool result whose call is in an earlier slice
/// comes back as the call's entry, under the call's key, so the page can put it in place of the one it has.
pub fn transcript_log(claude: &Path, session_id: &str, transcript: &str, cursor: Cursor) -> Result<LogPage, String> {
    // Both come from the front end; keep them to plain names so the path stays inside projects/.
    if !safe_name(session_id) || !safe_name(transcript) {
        return Err("Not a transcript name.".into());
    }
    let Some(dir) = project_dir(claude, session_id) else {
        // A queue worker's conversation, started with `--session-id`, has no file until Claude Code writes its first message.
        return if transcript == session_id { Ok(LogPage::default()) } else { Err("The session's transcripts were not found.".into()) };
    };
    let path = dir.join(format!("{transcript}.jsonl"));
    let mut file = std::fs::File::open(&path).map_err(|_| "The transcript could not be read.")?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let (lines, start, end) = match cursor {
        // A transcript shorter than the page has read was written again: open it afresh.
        Cursor::After(after) if after <= len => read_page_after(&path, after),
        Cursor::Before(before) => read_page_back(&mut file, before.min(len)),
        _ => read_page_back(&mut file, len),
    };
    // Sidechain lines are another agent's.
    let lines: Vec<Value> = lines.into_iter().filter(|v| v["isSidechain"] != true).collect();
    let (calls, results) = late_records(&mut file, cursor, &lines, start, end);
    let found: HashMap<&str, &Value> = lines.iter().chain(&results).filter_map(|v| Some((v["message"]["content"][0]["tool_use_id"].as_str()?, v))).collect();
    let mut entries: Vec<Entry> = calls.iter().chain(&lines).flat_map(|v| log_lines(v, &found)).collect();
    if start == 0 {
        mark_task(&mut entries);
    }
    Ok(LogPage { entries, start, end })
}

/// The records outside the slice `start..end` of `file` that `lines`, read from it for `cursor`, needs: for a refresh,
/// the calls of the results it holds; for an earlier page, the results of the calls it holds, which the page after it
/// may hold. Calls first, then results.
fn late_records(file: &mut std::fs::File, cursor: Cursor, lines: &[Value], start: u64, end: u64) -> (Vec<Value>, Vec<Value>) {
    match cursor {
        Cursor::After(_) => (find_records(LinesBack::new(file, start).map(|(_, l)| l), orphan_results(lines), call_ids), Vec::new()),
        Cursor::Before(_) => (Vec::new(), find_records(lines_from(file, end), unanswered_calls(lines), result_id)),
        Cursor::Open => (Vec::new(), Vec::new()),
    }
}

/// The first message of a transcript is the agent's task.
fn mark_task(entries: &mut [Entry]) {
    let Some(first) = entries.iter_mut().find(|e| matches!(e.kind, Kind::Message { .. })) else { return };
    let Kind::Message { text, auto } = &mut first.kind else { return };
    let (text, auto) = (std::mem::take(text), *auto);
    first.kind = Kind::Task { text, auto };
}

/// The JSON lines of the page that ends at byte `from` of `file`, with the offsets it starts and ends at. Read back
/// line by line until it holds `PAGE_MESSAGES` messages; it starts at the line of the oldest of them, or at the start
/// of the file when no message comes before that line. A line `from` cuts short, still being written, is left out.
fn read_page_back(file: &mut std::fs::File, from: u64) -> (Vec<Value>, u64, u64) {
    let mut back = LinesBack::new(file, from);
    // The cut-off line `from` ends in, empty when it ends a line.
    let end = back.next().map_or(0, |(at, _)| at);
    let mut read: Vec<(u64, Option<Value>)> = Vec::new();
    let mut messages = 0;
    // The lines read when the page first held enough messages.
    let mut full = None;
    for (at, line) in back {
        let v = serde_json::from_slice::<Value>(&line).ok();
        let count = v.as_ref().map_or(0, count_messages);
        if let Some(full) = full.filter(|_| count > 0) {
            // An older message: the page starts at the line of its own oldest one.
            read.truncate(full);
            let start = read.last().map_or(end, |(at, _)| *at);
            return (oldest_first(read), start, end);
        }
        read.push((at, v));
        messages += count;
        if messages >= PAGE_MESSAGES && full.is_none() {
            full = Some(read.len());
        }
    }
    // No message before these: the page reaches back to the start of the transcript.
    (oldest_first(read), 0, end)
}

/// The records among lines `read` newest first, oldest first; lines that are not JSON are left out.
fn oldest_first(read: Vec<(u64, Option<Value>)>) -> Vec<Value> {
    read.into_iter().rev().filter_map(|(_, v)| v).collect()
}

/// The messages in record `v`: the entries of the user's, the agent's or Harness's text it gives.
fn count_messages(v: &Value) -> usize {
    if v["isSidechain"] == true {
        return 0;
    }
    log_lines(v, &HashMap::new()).iter().filter(|e| matches!(e.kind, Kind::Task { .. } | Kind::Message { .. } | Kind::Text { .. })).count()
}

/// The whole JSON lines of the transcript at `path` from byte `from` on, with the offsets they start and end at. A last
/// line without its newline is still being written: it is left for the next read.
fn read_page_after(path: &Path, from: u64) -> (Vec<Value>, u64, u64) {
    let mut scan = NewLines { offset: from, lines: Vec::new() };
    scan_new_lines(path, &mut scan);
    (scan.lines, from, scan.offset)
}

/// The lines a refresh of the log reads, as `scan_new_lines` reads them.
#[derive(Default)]
struct NewLines {
    offset: u64,
    lines: Vec<Value>,
}

impl LineScan for NewLines {
    fn offset(&mut self) -> &mut u64 {
        &mut self.offset
    }

    fn note(&mut self, text: &str) {
        self.lines.extend(serde_json::from_str::<Value>(text).ok());
    }
}

/// The tool calls in `lines`, by id, whose results `lines` does not hold.
fn unanswered_calls(lines: &[Value]) -> HashSet<String> {
    let answered: HashSet<String> = lines.iter().flat_map(result_id).collect();
    lines.iter().flat_map(call_ids).filter(|id| !answered.contains(id)).collect()
}

/// The tool results in `lines`, by their calls' ids, whose calls `lines` does not hold.
fn orphan_results(lines: &[Value]) -> HashSet<String> {
    let called: HashSet<String> = lines.iter().flat_map(call_ids).collect();
    lines.iter().flat_map(result_id).filter(|id| !called.contains(id)).collect()
}

/// The ids of the tool calls in record `v`.
fn call_ids(v: &Value) -> Vec<String> {
    let blocks = v["message"]["content"].as_array().into_iter().flatten().filter(|b| v["type"] == "assistant" && b["type"] == "tool_use");
    blocks.filter_map(|b| b["id"].as_str().map(String::from)).collect()
}

/// The id of the call whose result record `v` holds; none for other records.
fn result_id(v: &Value) -> Vec<String> {
    v["message"]["content"][0]["tool_use_id"].as_str().map(String::from).into_iter().collect()
}

/// The records among `lines` that hold the calls or results `ids` names, as `holds` reads a record's ids; reading stops
/// once each id is found, or after `MAX_WINDOW_BYTES`.
fn find_records(lines: impl Iterator<Item = Vec<u8>>, mut ids: HashSet<String>, holds: fn(&Value) -> Vec<String>) -> Vec<Value> {
    let mut found = Vec::new();
    let mut read = 0;
    for line in lines {
        if ids.is_empty() || read > MAX_WINDOW_BYTES {
            break;
        }
        read += line.len() as u64;
        // Only a line that names an id is parsed.
        let text = String::from_utf8_lossy(&line);
        if !ids.iter().any(|id| text.contains(id.as_str())) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
        let wanted = ids.len();
        for id in holds(&v) {
            ids.remove(&id);
        }
        if ids.len() < wanted {
            found.push(v);
        }
    }
    found
}

/// The lines of `file` from byte `from` on, read as they are wanted.
fn lines_from(file: &mut std::fs::File, from: u64) -> impl Iterator<Item = Vec<u8>> + '_ {
    let at = file.seek(SeekFrom::Start(from)).is_ok();
    at.then(|| BufReader::new(file).split(b'\n').map_while(Result::ok)).into_iter().flatten()
}

/// The bytes `LinesBack` reads at a time.
const BACK_CHUNK: u64 = 64 * 1024;

/// The lines of a file before a byte offset, newest first, each with the offset it starts at. The first is the part
/// of a line before the offset: empty when the offset starts a line.
struct LinesBack<'a> {
    file: &'a mut std::fs::File,
    /// Where `buf` starts in the file.
    pos: u64,
    /// The bytes from `pos` up to the end of the next line, without its newline.
    buf: Vec<u8>,
    done: bool,
}

impl<'a> LinesBack<'a> {
    fn new(file: &'a mut std::fs::File, from: u64) -> Self {
        LinesBack { file, pos: from, buf: Vec::new(), done: false }
    }
}

impl Iterator for LinesBack<'_> {
    type Item = (u64, Vec<u8>);

    fn next(&mut self) -> Option<Self::Item> {
        while !self.done {
            if let Some(i) = self.buf.iter().rposition(|&b| b == b'\n') {
                let line = self.buf.split_off(i + 1);
                self.buf.truncate(i);
                return Some((self.pos + i as u64 + 1, line));
            }
            if self.pos == 0 {
                self.done = true;
                return Some((0, std::mem::take(&mut self.buf)));
            }
            let n = self.pos.min(BACK_CHUNK);
            let mut chunk = vec![0; n as usize];
            self.pos -= n;
            if self.file.seek(SeekFrom::Start(self.pos)).and_then(|_| self.file.read_exact(&mut chunk)).is_err() {
                self.done = true;
                return None;
            }
            chunk.append(&mut self.buf);
            self.buf = chunk;
        }
        None
    }
}

fn safe_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// An artifact a session published on claude.ai.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    title: String,
    url: String,
    /// The publish result's ISO 8601 time.
    published_at: Option<String>,
    /// The artifact's slug, or its address when the result has none: republishes share it.
    #[serde(skip)]
    key: String,
}

/// How far one transcript has been read for artifacts, and every publish found so far.
#[derive(Default)]
pub struct ArtifactScan {
    offset: u64,
    /// Publish calls whose result was not yet read: call id to tool name.
    pending: HashMap<String, String>,
    found: Vec<Artifact>,
}

/// Scans by transcript path, so a poll reads only what was written since the last one.
pub type ArtifactScans = Mutex<HashMap<PathBuf, ArtifactScan>>;

/// Claude Code's artifact tools that publish; the built-in `Artifact` tool publishes when called with no `action`.
const PUBLISH_TOOLS: [&str; 4] = [
    "mcp__claude-artifacts__publish_files",
    "mcp__claude-artifacts__publish_version",
    "mcp__claude-artifacts__edit_version",
    "mcp__claude-artifacts__create_from_type",
];

/// The artifacts session `session_id` published, newest first, one per artifact with its latest title. Addresses come
/// only from publish results, never from text that mentions one.
pub fn session_artifacts(claude: &Path, scans: &ArtifactScans, session_id: &str) -> Result<Vec<Artifact>, String> {
    if !safe_name(session_id) {
        return Err("Not a session id.".into());
    }
    let Some(dir) = project_dir(claude, session_id) else {
        return Ok(Vec::new());
    };
    let mut paths = vec![dir.join(format!("{session_id}.jsonl"))];
    // `subagents` is Claude Code's folder for the agents a session starts with its Agent tool; a session started outside
    // Harness can still have one, and what those agents publish is the session's work.
    if let Ok(entries) = std::fs::read_dir(dir.join(session_id).join("subagents")) {
        paths.extend(entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")));
    }
    let mut scans = scans.lock().map_err(|e| e.to_string())?;
    let mut all: Vec<Artifact> = Vec::new();
    for path in paths {
        let scan = scans.entry(path.clone()).or_default();
        scan_new_lines(&path, scan);
        all.extend(scan.found.iter().cloned());
    }
    all.sort_by(|a, b| b.published_at.cmp(&a.published_at));
    let mut out: Vec<Artifact> = Vec::new();
    for a in all {
        if !out.iter().any(|o| o.key == a.key) {
            out.push(a);
        }
    }
    Ok(out)
}

/// What one transcript holds, read a little further at each poll by `scan_new_lines`.
trait LineScan: Default {
    /// How far the transcript has been read, in bytes.
    fn offset(&mut self) -> &mut u64;
    /// Adds what the transcript line `text` holds.
    fn note(&mut self, text: &str);
}

/// Reads the transcript at `path` on from `scan`'s offset, adding each whole line to `scan`.
/// Starts over if the file is shorter than the offset.
fn scan_new_lines<S: LineScan>(path: &Path, scan: &mut S) {
    let Ok(mut file) = std::fs::File::open(path) else {
        return;
    };
    if file.metadata().map_or(0, |m| m.len()) < *scan.offset() {
        *scan = S::default();
    }
    if file.seek(SeekFrom::Start(*scan.offset())).is_err() {
        return;
    }
    let mut reader = BufReader::new(file);
    let mut line = Vec::new();
    loop {
        line.clear();
        // A last line without its newline is still being written: leave it for the next poll.
        if !matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) || !line.ends_with(b"\n") {
            break;
        }
        *scan.offset() += line.len() as u64;
        if let Ok(text) = std::str::from_utf8(&line) {
            scan.note(text);
        }
    }
}

impl LineScan for ArtifactScan {
    fn offset(&mut self) -> &mut u64 {
        &mut self.offset
    }

    /// Adds the publishes line `text` holds.
    fn note(&mut self, text: &str) {
        let Some(record) = parse_artifact_record(text, !self.pending.is_empty()) else {
            return;
        };
        for block in record["message"]["content"].as_array().into_iter().flatten() {
            if block["type"] == "tool_use" {
                note_publish_call(block, &mut self.pending);
            } else if let Some(name) = block["tool_use_id"].as_str().and_then(|id| self.pending.remove(id)) {
                self.found.extend(read_published_artifact(&record, block, &name));
            }
        }
    }
}

/// The transcript line `text` parsed, when it can hold a publish call or, with `has_pending`, a publish result.
fn parse_artifact_record(text: &str, has_pending: bool) -> Option<Value> {
    // Transcripts run to tens of megabytes, so only lines that can matter are parsed.
    let call = text.contains("\"name\":\"mcp__claude-artifacts__") || text.contains("\"name\":\"Artifact\"");
    let result = has_pending && text.contains("claude.ai/artifact/");
    if !call && !result {
        return None;
    }
    serde_json::from_str(text).ok()
}

/// Adds the `tool_use` `block` to `pending` when it is a publish call.
fn note_publish_call(block: &Value, pending: &mut HashMap<String, String>) {
    let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str()) else {
        return;
    };
    if PUBLISH_TOOLS.contains(&name) || (name == "Artifact" && block["input"]["action"].is_null()) {
        pending.insert(id.to_string(), name.to_string());
    }
}

/// The artifact that the result `block` of transcript `record`, for a call to tool `name`, published.
fn read_published_artifact(record: &Value, block: &Value, name: &str) -> Option<Artifact> {
    if block["is_error"] == true {
        return None;
    }
    // The built-in tool's result is an object on the record; an MCP tool's is JSON in its first text block.
    let result = if name == "Artifact" {
        record["toolUseResult"].clone()
    } else {
        let text = block["content"][0]["text"].as_str().or(block["content"].as_str()).unwrap_or_default();
        serde_json::from_str(text).unwrap_or_default()
    };
    // The address is handed to open_url, so only claude.ai's own are kept.
    let url = result["url"].as_str().filter(|u| u.starts_with("https://claude.ai/"))?;
    Some(Artifact {
        title: result["title"].as_str().unwrap_or(url).to_string(),
        url: url.to_string(),
        published_at: record["timestamp"].as_str().map(String::from),
        key: result["slug"].as_str().or(result["artifact_id"].as_str()).unwrap_or(url).to_string(),
    })
}

/// A transcript record as log entries: messages to the agent (sent or queued), its own text and its tool calls.
/// A compaction gives one marker at its boundary; its summary, tool results, system reminders and other records give none.
/// shortcut: relies on Claude Code's private transcript records and tool argument names.
fn log_lines(v: &Value, results: &HashMap<&str, &Value>) -> Vec<Entry> {
    if v["subtype"] == "compact_boundary" {
        return vec![make_entry(v, v["uuid"].as_str().unwrap_or_default().to_string(), Kind::Compacted)];
    }
    if v["isCompactSummary"] == true {
        return Vec::new();
    }
    // A message typed while the agent is working is saved only as a queued_command attachment, never as a user record.
    if v["type"] == "attachment" && v["attachment"]["type"] == "queued_command" {
        return list_prompts(v, &v["attachment"]["prompt"]);
    }
    if v["type"] == "user" {
        return list_prompts(v, &v["message"]["content"]);
    }
    if v["type"] != "assistant" {
        return Vec::new();
    }
    let blocks = v["message"]["content"].as_array().into_iter().flatten();
    blocks.enumerate().filter_map(|(i, b)| show_block(v, i, b, results)).collect()
}

/// The messages in `content` of user or queued_command record `v`, one entry each.
fn list_prompts(v: &Value, content: &Value) -> Vec<Entry> {
    read_texts(content).filter_map(message).enumerate().map(|(i, kind)| make_entry(v, make_key(v, i), kind)).collect()
}

/// Content block `b`, the `i`th of assistant record `v`, as an entry: its text, or its tool call with the call's
/// result from `results`. None for other blocks.
fn show_block(v: &Value, i: usize, b: &Value, results: &HashMap<&str, &Value>) -> Option<Entry> {
    let key = make_key(v, i);
    let record = results.get(b["id"].as_str().unwrap_or_default()).copied();
    let (key, kind) = match b["type"].as_str()? {
        "text" => (key, Kind::Text { text: b["text"].as_str()?.trim().to_string() }),
        "tool_use" => show_call(v, b, record, key)?,
        _ => return None,
    };
    Some(make_entry(v, key, kind))
}

/// The key of the `i`th block of record `v`.
fn make_key(v: &Value, i: usize) -> String {
    format!("{}:{i}", v["uuid"].as_str().unwrap_or_default())
}

/// An entry of record `v` under `key`, at the record's time.
fn make_entry(v: &Value, key: String, kind: Kind) -> Entry {
    Entry { key, time: v["timestamp"].as_str().map(String::from), kind }
}

/// Tool call `b` of record `v`, with the user `record` holding its result, as its entry's key and kind: an
/// AskUserQuestion with its answers once answered, else the call with its argument, change and result.
fn show_call(v: &Value, b: &Value, record: Option<&Value>, key: String) -> Option<(String, Kind)> {
    if b["name"] == "AskUserQuestion" {
        return Some((key, show_answers(b, record?)));
    }
    // Claude Code's record of what the call did, beside the result the model was given.
    let result = record.map(|r| &r["toolUseResult"]);
    let diff = diff(b, result);
    let arg = show_argument(v, &b["input"]);
    let result = record.map(|r| tool_output(&r["message"]["content"][0]["content"]));
    Some((key, Kind::Tool { name: b["name"].as_str()?.to_string(), arg, diff, result }))
}

/// The questions of AskUserQuestion call `b`, each with its answer from the user `record` holding the call's result.
fn show_answers(b: &Value, record: &Value) -> Kind {
    // Claude Code keeps the answers by question text; a declined or failed call has none, so show what the model was told.
    let answers = &record["toolUseResult"]["answers"];
    let told = tool_output(&record["message"]["content"][0]["content"]);
    let str = |q: &Value, k: &str| q[k].as_str().unwrap_or_default().to_string();
    let questions = b["input"]["questions"].as_array().into_iter().flatten().map(|q| Answered {
        header: str(q, "header"),
        question: str(q, "question"),
        answer: answers[q["question"].as_str().unwrap_or_default()].as_str().map_or_else(|| told.clone(), String::from),
    });
    Kind::Answered { questions: questions.collect() }
}

/// A tool call's argument for its log line, from the call's `input` in record `v`: the first non-blank line of its
/// first known argument, a file inside the agent's folder by its path from there, cut to 200 characters.
fn show_argument(v: &Value, input: &Value) -> String {
    let arg = ["file_path", "command", "pattern", "to", "description", "prompt", "query", "url", "path", "skill"]
        .iter()
        .find_map(|k| input[k].as_str())
        .and_then(|a| a.lines().find(|l| !l.trim().is_empty()))
        .unwrap_or_default()
        .trim();
    let cwd = v["cwd"].as_str().unwrap_or_default();
    let arg = arg.strip_prefix(cwd).and_then(|a| a.strip_prefix('/')).filter(|_| !cwd.is_empty()).unwrap_or(arg);
    match arg.char_indices().nth(200) {
        Some((i, _)) => format!("{}…", &arg[..i]),
        None => arg.to_string(),
    }
}

/// A tool result's text (a string, or text blocks), cut to its first 12 lines and 2,000 characters.
fn tool_output(content: &Value) -> String {
    let text = match content.as_str() {
        Some(s) => s.to_string(),
        None => content.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"),
    };
    let lines: Vec<&str> = text.trim_end().lines().collect();
    let mut out = lines[..lines.len().min(12)].join("\n");
    let mut cut = lines.len() > 12;
    if let Some((i, _)) = out.char_indices().nth(2000) {
        out.truncate(i);
        cut = true;
    }
    if cut {
        out.push('…');
    }
    out
}

/// The change an Edit or Write call makes: Claude Code's patch from the call's result, which has
/// line numbers and context, else (before the result lands, or on an error) the call's own
/// arguments, the old text as removed lines and the new as added.
fn diff(call: &Value, result: Option<&Value>) -> Option<Value> {
    let input = &call["input"];
    let lines = |k: &str, sign: char| -> Vec<String> {
        input[k].as_str().unwrap_or_default().lines().map(|l| format!("{sign}{l}")).collect()
    };
    let name = call["name"].as_str()?;
    if !matches!(name, "Edit" | "Write") {
        return None;
    }
    // A Write that creates a file has an empty patch.
    if let Some(patch) = result.map(|r| &r["structuredPatch"]).filter(|p| p.as_array().is_some_and(|a| !a.is_empty())) {
        return Some(patch.clone());
    }
    Some(if name == "Edit" {
        serde_json::json!([{ "lines": ([lines("old_string", '-'), lines("new_string", '+')].concat()) }])
    } else {
        let added = lines("content", '+');
        serde_json::json!([{ "oldStart": 0, "oldLines": 0, "newStart": 1, "newLines": added.len(), "lines": added }])
    })
}

/// A prompt, marked `auto` when Harness wrote it; None for system reminders, slash-command records and other text in
/// angle brackets.
fn message(text: &str) -> Option<Kind> {
    if text.starts_with("[Request interrupted") {
        return Some(Kind::Interrupted);
    }
    if text.starts_with('<') {
        return None;
    }
    let text = unwrap_pastes(text);
    let text = text.trim();
    let (auto, text) = text.strip_prefix(crate::tmux::HORSE).map_or((false, text), |rest| (true, rest));
    Some(Kind::Message { text: text.trim().to_string(), auto })
}

/// `text` without the `<pasted_content id="X">` … `</pasted_content id="X">` wrapper Claude Code puts
/// around pasted input, which is how Harness sends messages. Other angle-bracket text is kept.
/// shortcut: an empty paste (`>\n</…`) is left wrapped; Harness never sends an empty message.
fn unwrap_pastes(text: &str) -> String {
    const OPEN: &str = "<pasted_content id=\"";
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(OPEN) {
        let block = rest[i + OPEN.len()..].split_once("\">").and_then(|(id, body)| {
            if id.is_empty() || id.contains(['"', '<', '>', '\n']) {
                return None;
            }
            // Claude Code puts the pasted text on lines of its own; tags quoted inline in a message are text.
            let body = body.strip_prefix('\n')?;
            let close = format!("\n</pasted_content id=\"{id}\">");
            let end = body.find(&close)?;
            Some((&body[..end], &body[end + close.len()..]))
        });
        match block {
            Some((inner, after)) => {
                out.push_str(&rest[..i]);
                out.push_str(inner);
                rest = after;
            }
            // Not a whole block: keep the `<` and look on from after it.
            None => {
                out.push_str(&rest[..=i]);
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Model of the last assistant turn, whether the session is mid-task or waiting on a background task it started, whether it is asking, the question's text
/// (see `Session::question`), its unanswered AskUserQuestion (`Asked`), whether it is `Cold`, the tokens its context holds and the addresses of the
/// previews it left running (see `BackgroundTasks`), from the transcript. The session record's own `status` goes stale, so it is not used.
#[allow(clippy::type_complexity)]
fn read_transcript(
    dir: &Path,
    id: &str,
) -> Option<(Option<String>, bool, bool, Option<String>, Option<Asked>, Option<Cold>, Option<u64>, Vec<String>)> {
    let path = dir.join(format!("{id}.jsonl"));
    let recent = is_recent(&path, STALE);
    let idle = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    let mut lines = read_tail(&path)?;
    lines.reverse();
    let model = find_newest_model(&lines);
    let last_turn = lines.iter().find(|v| is_turn(v));
    // A session waiting on its own background task is at work however long the task stays quiet; a preview it left
    // running for the user is not work.
    let (waiting_on_task, previews) = read_background_tasks(&path);
    let working = (recent && last_turn.is_some_and(is_mid_turn)) || waiting_on_task;
    let asking = last_turn.is_some_and(|v| is_asking(v, working));
    let question = last_turn.filter(|_| asking).and_then(find_question);
    let asked = last_turn.filter(|_| asking).and_then(asked_in);
    let context = count_context_tokens(&lines);
    let cold = find_cold_cache(idle, context);
    Some((model, working, asking, question, asked, cold, context, previews))
}

/// How long after it starts a background task stops counting as open: the longest Claude Code lets one run, so a task
/// lost when Claude Code crashed cannot keep its session at work for ever.
const BACKGROUND_LIMIT: f64 = 2.0 * 60.0 * 60.0;

/// A background task that has not ended.
struct OpenTask {
    /// The unix time it started.
    start: f64,
    /// The address the agent gave with `harness preview` when it left the task running for the user to look at.
    preview: Option<String>,
}

/// The background tasks one transcript started that have not ended, read a little further at each poll. A task the
/// agent declared with `harness preview` is a preview: something left running for the user, not work it waits on.
#[derive(Default)]
struct BackgroundTasks {
    offset: u64,
    /// Task id to the task.
    open: HashMap<String, OpenTask>,
    /// Task id to the address declared for it before its start was read.
    declared: HashMap<String, String>,
}

impl BackgroundTasks {
    /// Starts, declares or ends the background tasks record `v` starts, declares as previews or ends.
    fn note_record(&mut self, v: &Value) {
        let started = v["toolUseResult"]["backgroundTaskId"].as_str();
        if let Some((id, start)) = started.zip(v["timestamp"].as_str().and_then(unix_secs)) {
            self.open.insert(id.to_string(), OpenTask { start, preview: self.declared.remove(id) });
        }
        for (id, url) in declared_previews(v) {
            match self.open.get_mut(&id) {
                Some(task) => task.preview = Some(url),
                None => _ = self.declared.insert(id, url),
            }
        }
        for id in ended_task_ids(v) {
            self.open.remove(&id);
            self.declared.remove(&id);
        }
    }

    /// The open tasks that started less than `BACKGROUND_LIMIT` before `now` (unix seconds), oldest first.
    fn fresh(&self, now: f64) -> Vec<&OpenTask> {
        let mut tasks: Vec<&OpenTask> = self.open.values().filter(|t| now - t.start < BACKGROUND_LIMIT).collect();
        tasks.sort_by(|a, b| a.start.total_cmp(&b.start));
        tasks
    }

    /// Whether a fresh task (see `fresh`) the session waits on, one that is not a preview, is still open.
    fn any_working(&self, now: f64) -> bool {
        self.fresh(now).iter().any(|t| t.preview.is_none())
    }

    /// The addresses of the fresh previews still open (see `fresh`), oldest first, each once.
    fn previews(&self, now: f64) -> Vec<String> {
        let mut urls: Vec<String> = Vec::new();
        for url in self.fresh(now).into_iter().filter_map(|t| t.preview.clone()) {
            if !urls.contains(&url) {
                urls.push(url);
            }
        }
        urls
    }
}

impl LineScan for BackgroundTasks {
    fn offset(&mut self) -> &mut u64 {
        &mut self.offset
    }

    fn note(&mut self, text: &str) {
        // Transcripts run to tens of megabytes, so only lines that can start, declare or end a task are parsed.
        let declares = text.contains("harness") && text.contains(" preview ");
        let matters = declares || ["\"backgroundTaskId\"", "<task-id>", "\"task_id\""].iter().any(|k| text.contains(k));
        if let Some(v) = matters.then(|| serde_json::from_str(text).ok()).flatten() {
            self.note_record(&v);
        }
    }
}

/// Scans by transcript path, so a poll reads only what was written since the last one.
static BACKGROUND_SCANS: LazyLock<Mutex<HashMap<PathBuf, BackgroundTasks>>> = LazyLock::new(Mutex::default);

/// Of the background tasks the transcript at `path` started (`run_in_background`, or a command moved to the background
/// when it ran past its timeout) that have not ended and started less than `BACKGROUND_LIMIT` ago: whether one is work
/// the session waits on, and the addresses of those declared as previews.
fn read_background_tasks(path: &Path) -> (bool, Vec<String>) {
    let mut scans = BACKGROUND_SCANS.lock().unwrap_or_else(|e| e.into_inner());
    let tasks = scans.entry(path.to_path_buf()).or_default();
    scan_new_lines(path, tasks);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    (tasks.any_working(now), tasks.previews(now))
}

/// The task id and address of each valid `harness preview <task-id> <url>` the Bash calls of assistant record `v` run.
fn declared_previews(v: &Value) -> Vec<(String, String)> {
    if v["type"] != "assistant" {
        return Vec::new();
    }
    let blocks = v["message"]["content"].as_array().into_iter().flatten();
    let commands = blocks.filter(|b| b["type"] == "tool_use" && b["name"] == "Bash").filter_map(|b| b["input"]["command"].as_str());
    commands.flat_map(find_preview_calls).collect()
}

/// The task id and address of each valid `harness preview` call in shell `command`; `harness` may be a quoted path.
fn find_preview_calls(command: &str) -> Vec<(String, String)> {
    let words: Vec<&str> = command.split_whitespace().map(|w| w.trim_matches(['\'', '"'])).collect();
    let calls = words.windows(4).filter(|w| w[0].rsplit('/').next() == Some("harness") && w[1] == "preview");
    calls.filter(|w| check_preview(w[2], w[3]).is_ok()).map(|w| (w[2].to_string(), w[3].to_string())).collect()
}

/// Checks `harness preview`'s arguments: a task id, and an http(s) address with a host.
fn check_preview(id: &str, url: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("The task id is empty.".into());
    }
    if !is_web_address(url) {
        return Err(format!("{url} is not an http or https address."));
    }
    Ok(())
}

/// Whether `url` is an http(s) address with a host and no whitespace.
fn is_web_address(url: &str) -> bool {
    let rest = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"));
    let host = rest.and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or_default();
    !host.is_empty() && !url.contains(char::is_whitespace)
}

/// `harness preview <task-id> <url>`: checks the arguments and confirms. Harness reads the call from the transcript.
pub fn preview_cli(args: &[String]) -> Result<String, String> {
    let [id, url] = args else {
        return Err(crate::usage("preview"));
    };
    check_preview(id, url)?;
    Ok(format!("Harness shows {url} on this agent's row until background task {id} ends."))
}

/// The ids of the background tasks record `v` says have ended: Claude Code's task notification, written as a user
/// record when the session is idle and as a queued command when it is mid-turn, or a TaskStop call's result.
fn ended_task_ids(v: &Value) -> Vec<String> {
    let notice = if v["type"] == "user" && v["origin"]["kind"] == "task-notification" {
        &v["message"]["content"]
    } else if v["type"] == "attachment" && v["attachment"]["type"] == "queued_command" {
        &v["attachment"]["prompt"]
    } else {
        &Value::Null
    };
    let mut ids: Vec<String> = read_texts(notice).flat_map(find_task_ids).collect();
    ids.extend(v["toolUseResult"]["task_id"].as_str().map(String::from));
    ids
}

/// Each `ID` in `<task-id>ID</task-id>` in `text`.
fn find_task_ids(text: &str) -> Vec<String> {
    text.split("<task-id>").skip(1).filter_map(|rest| rest.split_once("</task-id>")).map(|(id, _)| id.to_string()).collect()
}

/// The model of the newest assistant record, newest first in `lines`.
fn find_newest_model(lines: &[Value]) -> Option<String> {
    lines
        .iter()
        .filter(|v| v["type"] == "assistant")
        // Claude Code writes notices such as a usage-limit message as model "<synthetic>".
        .find_map(|v| v["message"]["model"].as_str().filter(|m| !m.starts_with('<')).map(String::from))
}

/// Whether record `v` is a turn of the main conversation: an answer or a prompt.
fn is_turn(v: &Value) -> bool {
    let content = &v["message"]["content"];
    v["isSidechain"] != true
        && (v["type"] == "assistant" || v["type"] == "user")
        // Local slash-command records such as <command-name>, not prompts.
        && !(v["type"] == "user" && content.as_str().is_some_and(|c| c.starts_with('<')))
}

/// Whether the session is mid-task with turn `v` its last: an answer that calls a tool or is still being written,
/// or a prompt that is not an interruption.
fn is_mid_turn(v: &Value) -> bool {
    let message = &v["message"];
    if v["type"] == "assistant" {
        return matches!(message["stop_reason"].as_str(), None | Some("tool_use"));
    }
    !read_texts(&message["content"]).any(|t| t.starts_with("[Request interrupted"))
}

/// A message's text: the content when it is a string, else its text blocks.
fn read_texts(content: &Value) -> impl Iterator<Item = &str> {
    let blocks = content.as_array().into_iter().flatten();
    content.as_str().into_iter().chain(blocks.filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()))
}

/// Whether the session waits on the user with turn `v` its last: an answer holding a question call or a secret
/// request, or, when not `working`, ending in a question.
fn is_asking(v: &Value, working: bool) -> bool {
    // Each content block is its own record, and an answered or declined question writes a user
    // tool_result record, so a last turn holding the AskUserQuestion (or a secret request) means it is unanswered.
    let mut blocks = v["message"]["content"].as_array().into_iter().flatten();
    let last_text = find_last_text(&v["message"]["content"]);
    v["type"] == "assistant" && (blocks.any(waits_for_answer) || !working && last_text.is_some_and(ends_in_question))
}

/// Whether content block `b` is a call that waits for the user: an AskUserQuestion or a secret request.
fn waits_for_answer(b: &Value) -> bool {
    b["type"] == "tool_use" && (b["name"] == "AskUserQuestion" || asks_for_secret(b))
}

/// Whether content block `b` is a Bash call running `harness secret request`, which waits for the user to paste the secret.
fn asks_for_secret(b: &Value) -> bool {
    b["name"] == "Bash" && b["input"]["command"].as_str().is_some_and(|c| c.contains("harness") && c.contains(" secret request "))
}

/// Whether `text` ends in a question mark, past any spaces, closing quotes, brackets and markdown emphasis.
fn ends_in_question(text: &str) -> bool {
    text.trim_end_matches(|c: char| c.is_whitespace() || "*_)\"'”’".contains(c)).ends_with('?')
}

/// The text of the last text block in `content`.
fn find_last_text(content: &Value) -> Option<&str> {
    content.as_array().into_iter().flatten().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).next_back()
}

/// What answer `v` asks: its AskUserQuestion's first question, else the last non-blank line of its last text.
fn find_question(v: &Value) -> Option<String> {
    let mut blocks = v["message"]["content"].as_array().into_iter().flatten();
    let asked = blocks.find(|b| b["type"] == "tool_use" && b["name"] == "AskUserQuestion");
    asked
        .and_then(|b| b["input"]["questions"][0]["question"].as_str())
        .or_else(|| find_last_text(&v["message"]["content"])?.lines().rev().find(|l| !l.trim().is_empty()))
        .map(String::from)
}

/// What the next message re-sends, from `lines` newest first: the newest request's whole context, or the summary
/// of a newer compaction.
fn count_context_tokens(lines: &[Value]) -> Option<u64> {
    lines.iter().filter(|v| v["isSidechain"] != true).find_map(count_record_context)
}

/// The context tokens record `v` gives: a compaction's summary, or a real answer's input, cache-read and cache-write tokens.
fn count_record_context(v: &Value) -> Option<u64> {
    if v["subtype"] == "compact_boundary" {
        return Some(v["compactMetadata"]["postTokens"].as_u64().unwrap_or(0));
    }
    let usage = &v["message"]["usage"];
    let synthetic = v["message"]["model"].as_str().is_some_and(|m| m.starts_with('<'));
    (v["type"] == "assistant" && !synthetic && usage.is_object()).then(|| {
        ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"].iter().filter_map(|k| usage[k].as_u64()).sum::<u64>()
    })
}

/// The session's `Cold` cache: idle for the cache's life, with more than `COLD_TOKENS` to re-send.
fn find_cold_cache(idle: Option<Duration>, context: Option<u64>) -> Option<Cold> {
    idle.filter(|age| *age >= CACHE_LIFE)
        .zip(context.filter(|t| *t > COLD_TOKENS))
        .map(|(age, tokens)| Cold { minutes: age.as_secs() / 60, tokens })
}

/// A dialog Claude Code draws in `pane` and never writes to the transcript, such as a choice of model, as an `Asked`
/// with one question for the page to show and answer.
// shortcut: reads the pane's screen on every poll for each session with no AskUserQuestion; read
// only idle ones if the tmux calls ever show up in the poll's time.
pub fn on_screen(pane: Option<&str>) -> Option<Asked> {
    let (text, choices, _) = crate::tmux::screen_dialog(pane?).ok()??;
    let options = choices.into_iter().map(|label| Choice { label, description: String::new() }).collect();
    let ask = Ask { question: text, header: "Claude Code".into(), options, multi_select: false };
    Some(Asked { time: String::new(), questions: vec![ask], screen: true })
}

/// The AskUserQuestion in assistant record `v`, with the record's time; None when it holds none or its input is not the expected form.
fn asked_in(v: &Value) -> Option<Asked> {
    let blocks = v["message"]["content"].as_array()?;
    let call = blocks.iter().find(|b| b["type"] == "tool_use" && b["name"] == "AskUserQuestion")?;
    let questions: Vec<Ask> = serde_json::from_value(call["input"]["questions"].clone()).ok()?;
    Some(Asked { time: v["timestamp"].as_str()?.to_string(), questions, screen: false }).filter(|a| !a.questions.is_empty())
}

/// Pane ids of every tmux pane (none when no tmux server runs, as when every agent runs without a terminal),
/// or None if tmux could not be asked.
pub fn live_panes() -> Option<HashSet<String>> {
    let out = Command::new("tmux").args(["list-panes", "-a", "-F", "#{pane_id}"]).output().ok()?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() && (err.contains("no server running") || err.contains("error connecting to")) {
        return Some(HashSet::new());
    }
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).lines().map(String::from).collect())
}

// A crashed session leaves its record behind, so check the process still exists.
// Shells out to `kill -0`, which is Unix only.
fn is_running(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests;
