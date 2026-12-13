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
use std::sync::Mutex;
use std::time::Duration;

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
        let (model, working, asking, question, asked, cold, _) =
            dir.as_deref().and_then(|d| read_transcript(d, id)).unwrap_or_default();
        s.cold = cold;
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

/// The JSON lines at the end of a transcript, oldest first: enough for 256 KiB of lines under 64 KiB each.
/// Transcripts run to megabytes and are polled, so only the tail is read. Lines of 64 KiB or more (a pasted
/// image is saved as base64 in its record) do not count toward the 256 KiB, so they cannot push the records
/// before them out; the window doubles until it holds enough, up to 16 MiB.
fn read_tail(path: &Path) -> Option<Vec<Value>> {
    read_back(path, |_| true)
}

/// As `read_tail`, with the window doubling further until `found` holds for its lines, up to the whole file or 16 MiB.
fn read_back(path: &Path, found: impl Fn(&[Value]) -> bool) -> Option<Vec<Value>> {
    const TAIL: usize = 256 * 1024;
    const BIG: usize = 64 * 1024;
    const MAX: u64 = 16 * 1024 * 1024;
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut window = TAIL as u64;
    loop {
        let start = len.saturating_sub(window);
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut tail = Vec::new();
        file.read_to_end(&mut tail).ok()?;
        let big: usize = tail.split(|&b| b == b'\n').map(<[u8]>::len).filter(|&n| n >= BIG).sum();
        let last = start == 0 || window >= MAX;
        if last || tail.len() - big >= TAIL {
            // The first line is usually cut off and fails to parse.
            let lines: Vec<Value> = String::from_utf8_lossy(&tail).lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
            if last || found(&lines) {
                return Some(lines);
            }
        }
        window *= 2;
    }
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
        let m = &v["message"];
        if v["type"] == "assistant" && !m["model"].as_str().is_some_and(|m| m.starts_with('<')) {
            last = at.or(last);
            // Claude Code writes each content block of one answer as its own record, each with the answer's usage.
            if m["usage"].is_object() && seen.insert(format!("{}/{}", m["id"].as_str().unwrap_or_default(), v["requestId"].as_str().unwrap_or_default())) {
                let n = |k: &str| m["usage"][k].as_u64().unwrap_or(0);
                for (t, k) in u.tokens.iter_mut().zip(["input_tokens", "output_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"]) {
                    *t += n(k);
                }
            }
            if main && v["isSidechain"] != true {
                u.model = m["model"].as_str().map(String::from).or(u.model.take());
            }
            for b in m["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "tool_use") {
                if !seen.insert(b["id"].as_str().unwrap_or_default().to_string()) {
                    continue;
                }
                let program = if b["name"] == "Bash" { b["input"]["command"].as_str().and_then(|c| c.split_whitespace().find(|w| !w.contains('='))).unwrap_or_default() } else { "" };
                *u.tools.entry((b["name"].as_str().unwrap_or_default().to_string(), program.to_string())).or_default() += 1;
            }
        }
        let content = &m["content"];
        let prompt = v["type"] == "user"
            && v["isMeta"] != true
            && v["isSidechain"] != true
            && (content.as_str().is_some_and(|c| !c.starts_with('<'))
                || content.as_array().is_some_and(|b| b.iter().any(|b| b["type"] == "text")));
        if main && prompt {
            u.agent_secs += start.zip(last).map_or(0.0, |(s, l)| (l - s).max(0.0));
            (start, last) = (at, None);
        }
    }
    u.agent_secs += start.zip(last).map_or(0.0, |(s, l)| (l - s).max(0.0));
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

/// The JSON lines in the first 64 KiB of a transcript, read lazily so a caller can stop early.
fn read_head(path: &Path) -> Option<impl Iterator<Item = Value>> {
    let file = std::fs::File::open(path).ok()?;
    let lines = BufReader::new(file.take(64 * 1024)).split(b'\n').map_while(Result::ok);
    Some(lines.filter_map(|l| serde_json::from_slice(&l).ok()))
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
    let arg = |k: &str| input[k].as_str().map(str::trim).unwrap_or_default();
    let file = |k: &str| Path::new(arg(k)).file_name().and_then(|f| f.to_str()).unwrap_or_default().to_string();
    let say = |verb: &str, what: String, otherwise: &str| if what.is_empty() { otherwise.to_string() } else { format!("{verb} {what}") };
    match name {
        "Bash" => say("Running", program(arg("command")), "Running a command"),
        "Read" => say("Reading", file("file_path"), "Reading a file"),
        "Edit" | "MultiEdit" => say("Editing", file("file_path"), "Editing a file"),
        "NotebookEdit" => say("Editing", file("notebook_path"), "Editing a notebook"),
        "Write" => say("Writing", file("file_path"), "Writing a file"),
        "Grep" => say("Searching for", arg("pattern").to_string(), "Searching the code"),
        "Glob" => say("Finding", arg("pattern").to_string(), "Finding files"),
        "Skill" => say("Running", Some(arg("skill").trim_start_matches('/')).filter(|s| !s.is_empty()).map(|s| format!("/{s}")).unwrap_or_default(), "Running a skill"),
        "Agent" | "Task" => "Starting an agent".to_string(),
        "WebSearch" => say("Searching the web for", arg("query").to_string(), "Searching the web"),
        "WebFetch" => say("Reading", arg("url").split('/').nth(2).unwrap_or_default().to_string(), "Reading a web page"),
        "AskUserQuestion" => "Asking a question".to_string(),
        "TodoWrite" => "Updating its to-do list".to_string(),
        _ => format!("Using {}", name.rsplit("__").next().unwrap_or(name).replace('_', " ")),
    }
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

/// Whether the session `id` in `dir` is mid-turn, whether its last turn asks the user something, and its unanswered
/// AskUserQuestion, and the tokens its context holds; false, false, None and None with no transcript.
pub fn turn(dir: &Path, id: &str) -> (bool, bool, Option<Asked>, Option<u64>) {
    read_transcript(dir, id).map_or((false, false, None, None), |(_, working, asking, _, asked, _, tokens)| (working, asking, asked, tokens))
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
    /// The agent's task: the first message it was given, shown even when outside the tail.
    Task { text: String },
    /// A prompt.
    Message { text: String },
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
    /// Records left out between the task and the tail.
    Gap,
    /// Claude Code's "[Request interrupted by user…]" line: the user stopped the agent's turn.
    Interrupted,
}

/// One question of an answered AskUserQuestion and the answer chosen.
#[derive(Serialize)]
struct Answered {
    header: String,
    question: String,
    answer: String,
}

/// What an agent was asked, what it said and the tools it called, from the transcript at
/// `<session's projects/ child>/<transcript>.jsonl`: its task, then the end of the transcript.
/// `running`: the shell command the agent's tmux pane shows running, added as its last call until the transcript has it.
/// Log entries for messages Claude Code sent that Harness has no reading for, each shown as its raw JSON.
pub fn raw_entries(values: &[Value]) -> Vec<Entry> {
    values
        .iter()
        .enumerate()
        .map(|(i, v)| Entry { key: format!("raw-{i}"), time: None, kind: Kind::Text { text: format!("```json\n{}\n```", serde_json::to_string_pretty(v).unwrap_or_default()) } })
        .collect()
}

pub fn transcript_log(claude: &Path, session_id: &str, transcript: &str, running: Option<&str>) -> Result<Vec<Entry>, String> {
    // Both come from the front end; keep them to plain names so the path stays inside projects/.
    if !safe_name(session_id) || !safe_name(transcript) {
        return Err("Not a transcript name.".into());
    }
    let Some(dir) = project_dir(claude, session_id) else {
        // A queue worker's conversation, started with `--session-id`, has no file until Claude Code writes its first message.
        return if transcript == session_id { Ok(Vec::new()) } else { Err("The session's transcripts were not found.".into()) };
    };
    let path = dir.join(format!("{transcript}.jsonl"));
    let lines = read_tail(&path).ok_or("The transcript could not be read.")?;
    // Sidechain lines are another agent's.
    let ours = |v: &Value| v["isSidechain"] != true;
    let mut out = restore_lost_task(&path, &lines, &ours);
    // Tool result records by call id.
    let results: HashMap<&str, &Value> =
        lines.iter().filter_map(|v| Some((v["message"]["content"][0]["tool_use_id"].as_str()?, v))).collect();
    for v in lines.iter().filter(|v| ours(v)) {
        out.extend(log_lines(v, &results));
    }
    if let Some(command) = running {
        push_running_command(&mut out, command);
    }
    keep_last_result(&mut out);
    Ok(out)
}

/// The agent's task, read from the head of the transcript at `path`, and a gap entry, when the tail `lines` no longer holds it.
fn restore_lost_task(path: &Path, lines: &[Value], ours: &dyn Fn(&Value) -> bool) -> Vec<Entry> {
    let mut out = Vec::new();
    // shortcut: assumes the task is within the first 64 KiB, as it is (at about 11 KiB) today.
    let none = HashMap::new();
    let task = read_head(path).and_then(|mut h| h.find(|v| v["type"] == "user" && ours(v) && !log_lines(v, &none).is_empty()));
    if let Some(task) = task.filter(|t| !lines.iter().any(|v| v["uuid"] == t["uuid"])) {
        out.extend(log_lines(&task, &none).into_iter().map(|mut e| {
            if let Kind::Message { text } = e.kind {
                e.kind = Kind::Task { text };
            }
            e
        }));
        out.push(Entry { key: "gap".into(), time: None, kind: Kind::Gap });
    }
    out
}

/// Adds the Bash `command` the pane shows running as the last call, until the transcript has it.
fn push_running_command(out: &mut Vec<Entry>, command: &str) {
    // Claude Code writes a call to the transcript up to seconds after it starts, so a short one would show only once done.
    let last_call = out.iter().rev().find_map(|e| match &e.kind {
        Kind::Tool { name, arg, result, .. } => Some((name == "Bash", arg.as_str(), result.is_none())),
        _ => None,
    });
    let shown = command.trim_end_matches('…');
    // Not when the transcript has a call still running, or the pane still shows the one just finished.
    if !last_call.is_some_and(|(bash, arg, open)| open || bash && arg.starts_with(shown)) {
        let kind = Kind::Tool { name: "Bash".into(), arg: command.into(), diff: None, result: None };
        out.push(Entry { key: format!("running:{command}"), time: None, kind });
    }
}

/// Clears every tool result but the last.
fn keep_last_result(out: &mut [Entry]) {
    // The log is polled every second, often over a phone's connection, and only the last response is shown.
    let mut tools = out.iter_mut().rev().filter_map(|e| match &mut e.kind {
        Kind::Tool { result, .. } => Some(result),
        _ => None,
    });
    tools.next();
    tools.for_each(|r| *r = None);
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
        scan_artifacts(&path, scan);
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

/// Reads the transcript at `path` on from `scan.offset`, adding the publishes it finds to `scan`.
/// Starts over if the file is shorter than the offset.
fn scan_artifacts(path: &Path, scan: &mut ArtifactScan) {
    let Ok(mut file) = std::fs::File::open(path) else {
        return;
    };
    if file.metadata().map_or(0, |m| m.len()) < scan.offset {
        *scan = ArtifactScan::default();
    }
    if file.seek(SeekFrom::Start(scan.offset)).is_err() {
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
        scan.offset += line.len() as u64;
        let has_pending = !scan.pending.is_empty();
        let Some(record) = std::str::from_utf8(&line).ok().and_then(|text| parse_artifact_record(text, has_pending)) else {
            continue;
        };
        for block in record["message"]["content"].as_array().into_iter().flatten() {
            if block["type"] == "tool_use" {
                note_publish_call(block, &mut scan.pending);
            } else if let Some(name) = block["tool_use_id"].as_str().and_then(|id| scan.pending.remove(id)) {
                scan.found.extend(read_published_artifact(&record, block, &name));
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
/// Tool results, system reminders and other records give none.
/// shortcut: relies on Claude Code's private transcript records and tool argument names.
fn log_lines(v: &Value, results: &HashMap<&str, &Value>) -> Vec<Entry> {
    let uuid = v["uuid"].as_str().unwrap_or_default();
    let time = v["timestamp"].as_str().map(String::from);
    let entry = |key: String, kind: Kind| Entry { key, time: time.clone(), kind };
    // A message typed while the agent is working is saved only as a queued_command attachment, never as a user record.
    let queued = v["type"] == "attachment" && v["attachment"]["type"] == "queued_command";
    let content = if queued { &v["attachment"]["prompt"] } else { &v["message"]["content"] };
    let blocks = content.as_array().into_iter().flatten();
    if v["type"] == "user" || queued {
        let texts = content.as_str().into_iter().chain(
            blocks.filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()),
        );
        return texts.filter_map(message).enumerate().map(|(i, k)| entry(format!("{uuid}:{i}"), k)).collect();
    }
    if v["type"] != "assistant" {
        return Vec::new();
    }
    blocks
        .enumerate()
        .filter_map(|(i, b)| {
            let mut key = format!("{uuid}:{i}");
            let kind = match b["type"].as_str()? {
                "text" => Kind::Text { text: b["text"].as_str()?.trim().to_string() },
                "tool_use" if b["name"] == "AskUserQuestion" => {
                    let record = results.get(b["id"].as_str().unwrap_or_default())?;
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
                "tool_use" => {
                    let input = &b["input"];
                    let arg = ["file_path", "command", "pattern", "to", "description", "prompt", "query", "url", "path", "skill"]
                        .iter()
                        .find_map(|k| input[k].as_str())
                        .and_then(|a| a.lines().find(|l| !l.trim().is_empty()))
                        .unwrap_or_default()
                        .trim();
                    // A file inside the agent's folder by its path from there.
                    let cwd = v["cwd"].as_str().unwrap_or_default();
                    let arg = arg.strip_prefix(cwd).and_then(|a| a.strip_prefix('/')).filter(|_| !cwd.is_empty()).unwrap_or(arg);
                    let arg = match arg.char_indices().nth(200) {
                        Some((i, _)) => format!("{}…", &arg[..i]),
                        None => arg.to_string(),
                    };
                    let record = results.get(b["id"].as_str().unwrap_or_default()).copied();
                    // Claude Code's record of what the call did, beside the result the model was given.
                    let result = record.map(|r| &r["toolUseResult"]);
                    let diff = diff(b, result);
                    // Entries are drawn once per key, so the result's patch replacing the fallback needs a new one.
                    if diff.is_some() && result.is_some() {
                        key.push_str(":done");
                    }
                    let result = record.map(|r| tool_output(&r["message"]["content"][0]["content"]));
                    Kind::Tool { name: b["name"].as_str()?.to_string(), arg, diff, result }
                }
                _ => return None,
            };
            Some(entry(key, kind))
        })
        .collect()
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

/// A prompt; None for system reminders, slash-command records and other text in angle brackets.
fn message(text: &str) -> Option<Kind> {
    if text.starts_with("[Request interrupted") {
        return Some(Kind::Interrupted);
    }
    (!text.starts_with('<')).then(|| Kind::Message { text: unwrap_pastes(text).trim().to_string() })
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

/// Model of the last assistant turn, whether the session is mid-task, whether it is asking, the question's text
/// (see `Session::question`), its unanswered AskUserQuestion (`Asked`), whether it is `Cold` and the tokens its context holds, from the transcript. The session record's own
/// `status` goes stale, so it is not used.
#[allow(clippy::type_complexity)]
fn read_transcript(
    dir: &Path,
    id: &str,
) -> Option<(Option<String>, bool, bool, Option<String>, Option<Asked>, Option<Cold>, Option<u64>)> {
    let path = dir.join(format!("{id}.jsonl"));
    let recent = is_recent(&path, STALE);
    let idle = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    let mut lines = read_tail(&path)?;
    lines.reverse();
    let model = lines
        .iter()
        .filter(|v| v["type"] == "assistant")
        // Claude Code writes notices such as a usage-limit message as model "<synthetic>".
        .find_map(|v| v["message"]["model"].as_str().filter(|m| !m.starts_with('<')).map(String::from));
    let last_turn = lines.iter().find(|v| {
        let content = &v["message"]["content"];
        v["isSidechain"] != true
            && (v["type"] == "assistant" || v["type"] == "user")
            // Local slash-command records such as <command-name>, not prompts.
            && !(v["type"] == "user" && content.as_str().is_some_and(|c| c.starts_with('<')))
    });
    let working = recent
        && last_turn.is_some_and(|v| {
            let message = &v["message"];
            if v["type"] == "assistant" {
                return matches!(message["stop_reason"].as_str(), None | Some("tool_use"));
            }
            let content = &message["content"];
            let blocks = content.as_array().into_iter().flatten();
            let mut texts = content
                .as_str()
                .into_iter()
                .chain(blocks.filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()));
            !texts.any(|t| t.starts_with("[Request interrupted"))
        });
    // Each content block is its own record, and an answered or declined question writes a user
    // tool_result record, so a last turn holding the AskUserQuestion (or a secret request) means it is unanswered.
    let asking = last_turn.is_some_and(|v| {
        let mut blocks = v["message"]["content"].as_array().into_iter().flatten();
        let ends_in_question = |t: &str| {
            t.trim_end_matches(|c: char| c.is_whitespace() || "*_)\"'”’".contains(c)).ends_with('?')
        };
        let last_text = blocks.clone().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).last();
        // A Bash call still running `harness secret request` waits for the user to paste the secret.
        let secret = |b: &Value| b["name"] == "Bash" && b["input"]["command"].as_str().is_some_and(|c| c.contains("harness") && c.contains(" secret request "));
        v["type"] == "assistant"
            && (blocks.any(|b| b["type"] == "tool_use" && (b["name"] == "AskUserQuestion" || secret(b)))
                || !working && last_text.is_some_and(ends_in_question))
    });
    let question = last_turn.filter(|_| asking).and_then(|v| {
        let blocks = v["message"]["content"].as_array().into_iter().flatten();
        let asked = blocks.clone().find(|b| b["type"] == "tool_use" && b["name"] == "AskUserQuestion");
        asked
            .and_then(|b| b["input"]["questions"][0]["question"].as_str())
            .or_else(|| {
                let text = blocks.filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).last()?;
                text.lines().rev().find(|l| !l.trim().is_empty())
            })
            .map(String::from)
    });
    let asked = last_turn.filter(|_| asking).and_then(asked_in);
    // What the next message re-sends: the newest request's whole context, or the summary of a newer compaction.
    let context = lines.iter().filter(|v| v["isSidechain"] != true).find_map(|v| {
        if v["subtype"] == "compact_boundary" {
            return Some(v["compactMetadata"]["postTokens"].as_u64().unwrap_or(0));
        }
        let usage = &v["message"]["usage"];
        let synthetic = v["message"]["model"].as_str().is_some_and(|m| m.starts_with('<'));
        (v["type"] == "assistant" && !synthetic && usage.is_object()).then(|| {
            ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"].iter().filter_map(|k| usage[k].as_u64()).sum::<u64>()
        })
    });
    let cold = idle
        .filter(|age| *age >= CACHE_LIFE)
        .zip(context.filter(|t| *t > COLD_TOKENS))
        .map(|(age, tokens)| Cold { minutes: age.as_secs() / 60, tokens });
    Some((model, working, asking, question, asked, cold, context))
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
