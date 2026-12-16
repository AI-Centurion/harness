//! Each Claude account's usage limits, as Claude Code reports them, in one file per account in a folder of the app's
//! data folder. The app binary itself is the status line and the `StopFailure` and `Stop` hook of every Claude session it
//! starts (`harness statusline <folder>`, `harness limit-hit <folder>`, `harness stop-failure <folder>` and
//! `harness turn-end <folder>`, see `settings`); the account comes from the session's `HARNESS_ACCOUNT` (see
//! `tmux::set_account`). The files hold percentages and times only, in `stops` the time and error type of each session's
//! last failed turn (see `stop_failure`), and in `ends` the time each session's last turn ended (see `turn_ended`).
//! No Tauri.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

/// How long an account counts as at its limit after a refusal when Claude Code gave no reset time: the five-hour window.
const UNKNOWN_RESET: u64 = 5 * 60 * 60;
const WEEK: u64 = 7 * 24 * 60 * 60;

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The `--settings` JSON that makes `hook_binary` the status line, the rate-limit hook, the hook of every other failed
/// turn and the hook of every turn's end, writing into `dir`, and lets sandboxed commands reach the secrets socket.
pub fn settings(dir: &Path) -> Result<String, String> {
    let exe = hook_binary(std::env::current_exe().map_err(|e| e.to_string())?);
    let run = |what: &str| {
        format!(
            "{} {what} {}",
            crate::tmux::shell_quote(&exe.to_string_lossy()),
            crate::tmux::shell_quote(&dir.to_string_lossy())
        )
    };
    Ok(json!({
        "statusLine": { "type": "command", "command": run("statusline") },
        "hooks": { "StopFailure": [
            { "matcher": "rate_limit", "hooks": [{ "type": "command", "command": run("limit-hit") }] },
            // No matcher: every error type, the usage limit too.
            { "hooks": [{ "type": "command", "command": run("stop-failure") }] }
        ], "Stop": [
            // The end of every turn that did not fail.
            { "hooks": [{ "type": "command", "command": run("turn-end") }] }
        ] },
        // So `harness secret request` reaches the app from a sandboxed Bash command.
        "sandbox": { "network": { "allowUnixSockets": crate::secrets::socket_paths() } }
    })
    .to_string())
}

/// The binary Claude Code runs as the status line and hooks: `harness-command` next to the running binary `exe`, which
/// starts without loading the app's window libraries; `exe` itself when it is missing, as in a build without it.
fn hook_binary(exe: PathBuf) -> PathBuf {
    let command = exe.with_file_name("harness-command");
    if command.is_file() { command } else { exe }
}

/// The session's account if it is a name the app gave (see `accounts`): no path separators can come from it. None for
/// a DeepSeek account's session, which has no Claude limits to write.
fn account() -> Option<String> {
    let deepseek = std::env::var(crate::accounts::KIND_VAR).is_ok_and(|k| k == "deepseek");
    std::env::var("HARNESS_ACCOUNT").ok().filter(|a| is_account(a) && !deepseek)
}

/// Whether `a` can be an account name the app gave, and so a file name with no path separators in it.
fn is_account(a: &str) -> bool {
    !a.is_empty() && a.len() <= 40 && a.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.@".contains(&b))
}

fn file(dir: &Path, account: &str, ext: &str) -> PathBuf {
    dir.join(format!("{account}.{ext}"))
}

/// Replaces `path` whole, so a reader never sees half a file.
fn write(path: &Path, text: &str) {
    let tmp = path.with_extension("tmp");
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).and_then(|_| std::fs::write(&tmp, text)).and_then(|_| std::fs::rename(&tmp, path));
}

/// `harness <what> <dir>`, run by Claude Code; returns the exit code.
pub fn run(what: &str, dir: &Path) -> i32 {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    let account = account();
    match what {
        "limit-hit" => {
            if let Some(a) = account {
                mark_limit_hit(dir, &a);
            }
            0
        }
        "stop-failure" => {
            record_failed_turn(dir, &serde_json::from_slice(&input).unwrap_or(Value::Null));
            0
        }
        "turn-end" => {
            record_turn_end(dir, &serde_json::from_slice(&input).unwrap_or(Value::Null));
            0
        }
        _ => {
            let data: Value = serde_json::from_slice(&input).unwrap_or(Value::Null);
            if let (Some(id), Some(size)) = (data["session_id"].as_str(), data["context_window"]["context_window_size"].as_u64()) {
                record_context_window(dir, id, size);
            }
            if let Some(a) = account {
                record_status_line_usage(dir, &a, &data);
            }
            users_status_line(&data, &input)
        }
    }
}

/// Refused: `account` is at its limit until its most used open window resets, or for five hours when none is known.
fn mark_limit_hit(dir: &Path, account: &str) {
    let now = now();
    let open = windows(dir, account).into_iter().filter(|w| w.1 > now);
    let until = open.max_by(|x, y| x.0.total_cmp(&y.0)).map_or(now + UNKNOWN_RESET, |w| w.1);
    write(&file(dir, account, "hit"), &until.to_string());
}

/// Writes the time and error type of the failed turn the `StopFailure` hook's input `data` reports, for its session.
fn record_failed_turn(dir: &Path, data: &Value) {
    let Some(id) = data["session_id"].as_str().filter(|id| is_session_id(id)) else { return };
    let error = data["error"].as_str().filter(|e| !e.is_empty() && e.len() <= 40 && !e.contains(char::is_whitespace)).unwrap_or("unknown");
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    write(&stop_file(dir, id), &format!("{at} {error}"));
}

/// Writes the time the turn the `Stop` hook's input `data` reports ended, for its session. In its own folder, so a
/// turn's end never replaces a failure's record.
fn record_turn_end(dir: &Path, data: &Value) {
    let Some(id) = data["session_id"].as_str().filter(|id| is_session_id(id)) else { return };
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    write(&end_file(dir, id), &at.to_string());
}

/// Writes `account`'s usage from the status line's input `data`, when it has `rate_limits`: only the two windows'
/// numbers are kept.
fn record_status_line_usage(dir: &Path, account: &str, data: &Value) {
    let Some(limits) = data.get("rate_limits") else { return };
    let pick = |w: &str| limits.get(w).map(|l| json!({ "used_percentage": l.get("used_percentage"), "resets_at": l.get("resets_at") }));
    record(dir, account, pick("five_hour"), pick("seven_day"));
}

/// Writes `account`'s usage file whole, in the shape `windows` reads: each window `{"used_percentage", "resets_at"}`.
/// A name that cannot be an account is ignored.
pub fn record(dir: &Path, account: &str, five_hour: Option<Value>, seven_day: Option<Value>) {
    if is_account(account) {
        write(&file(dir, account, "json"), &json!({ "five_hour": five_hour, "seven_day": seven_day }).to_string());
    }
}

/// The five-hour and weekly windows of a `rate_limit_event` line, which a `claude -p` session writes after its
/// requests instead of running the status line, converted to `record`'s shape. None for any other line.
pub fn from_rate_limit_event(v: &Value) -> Option<(Option<Value>, Option<Value>)> {
    if v["type"] != "rate_limit_event" {
        return None;
    }
    let windows = v.get("rate_limit_info")?.get("unifiedWindows")?;
    let pick = |w: &str| {
        let w = windows.get(w)?;
        Some(json!({ "used_percentage": w.get("utilization")?.as_f64()? * 100.0, "resets_at": w.get("resetsAt")?.as_u64()? }))
    };
    Some((pick("five_hour"), pick("seven_day")))
}

/// Runs the status line the user configured, if any, with the same input, its output going straight to Claude Code:
/// `--settings` replaced it for this session. Looked up as Claude Code ranks the files, local project settings first.
// shortcut: managed settings and the user's `padding` are not read; add them if someone uses them.
fn users_status_line(data: &Value, input: &[u8]) -> i32 {
    let cwd = data.get("cwd").and_then(Value::as_str).map(PathBuf::from).or_else(|| std::env::current_dir().ok());
    let config = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude")));
    let mut files = Vec::new();
    if let Some(c) = &cwd {
        files.push(c.join(".claude/settings.local.json"));
        files.push(c.join(".claude/settings.json"));
    }
    if let Some(c) = &config {
        files.push(c.join("settings.json"));
    }
    let command = files.iter().find_map(|f| {
        let v: Value = serde_json::from_slice(&std::fs::read(f).ok()?).ok()?;
        v.get("statusLine")?.get("command")?.as_str().map(String::from)
    });
    let Some(command) = command else { return 0 };
    let child = Command::new("/bin/sh").args(["-c", &command]).stdin(Stdio::piped()).spawn();
    let Ok(mut child) = child else { return 1 };
    if let Some(mut s) = child.stdin.take() {
        let _ = s.write_all(input);
    }
    child.wait().ok().and_then(|s| s.code()).unwrap_or(1)
}

/// The account's windows as last reported: (percent used, reset time, the window's name for the user).
pub fn windows(dir: &Path, account: &str) -> Vec<(f64, u64, &'static str)> {
    let usage: Value = std::fs::read(file(dir, account, "json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    [("five_hour", "five-hour"), ("seven_day", "weekly")]
        .iter()
        .filter_map(|&(w, name)| {
            let w = usage.get(w)?;
            Some((w.get("used_percentage")?.as_f64()?, w.get("resets_at")?.as_u64()?, name))
        })
        .collect()
}

/// The percent of a window at which Claude stops answering.
pub const HARD_LIMIT: f64 = 100.0;

/// When the account's usage comes back, if it is at `threshold` now: the reset of a window used to `threshold` percent
/// or more (`HARD_LIMIT` for the limit itself, an account's switch threshold for Automatic), or the time the hook wrote
/// at a refusal.
pub fn limited_until(dir: &Path, account: &str, now: u64, threshold: f64) -> Option<u64> {
    let full = windows(dir, account).into_iter().filter(|w| w.0 >= threshold && w.1 > now).map(|w| w.1).max();
    let hit = std::fs::read_to_string(file(dir, account, "hit")).ok().and_then(|t| t.trim().parse::<u64>().ok()).filter(|&t| t > now);
    full.max(hit)
}

/// Claude Code's session ids are UUIDs; nothing else names a file.
fn is_session_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn stop_file(dir: &Path, session: &str) -> PathBuf {
    dir.join("stops").join(session)
}

fn end_file(dir: &Path, session: &str) -> PathBuf {
    dir.join("ends").join(session)
}

fn window_file(dir: &Path, session: &str) -> PathBuf {
    dir.join("windows").join(session)
}

/// Writes the size of session `session`'s context window, in tokens, as Claude Code reports it: the status line's
/// `context_window.context_window_size` in a terminal, a `result`'s `modelUsage` for an agent run with `claude -p`.
/// The status line runs at every update, so the file is written only when the size changes.
pub fn record_context_window(dir: &Path, session: &str, size: u64) {
    if is_session_id(session) && size > 0 && context_window(dir, session) != Some(size) {
        write(&window_file(dir, session), &size.to_string());
    }
}

/// The size of session `session`'s context window as last recorded, if one was.
pub fn context_window(dir: &Path, session: &str) -> Option<u64> {
    if !is_session_id(session) {
        return None;
    }
    std::fs::read_to_string(window_file(dir, session)).ok()?.trim().parse().ok()
}

/// The error type (`rate_limit`, `server_error`, …) of session `session`'s last failed turn, while nothing came after
/// it: its transcript in `records` (`sessions::records_dir`) holds no prompt or reply newer than the failure. One that
/// did is forgotten.
pub fn stop_failure(dir: &Path, records: &Path, session: &str) -> Option<String> {
    if !is_session_id(session) {
        return None;
    }
    let path = stop_file(dir, session);
    let text = std::fs::read_to_string(&path).ok()?;
    let (at, error) = text.trim().split_once(' ')?;
    let at: f64 = at.parse().ok()?;
    if crate::sessions::active_since(&records.join(format!("{session}.jsonl")), at) {
        let _ = std::fs::remove_file(&path);
        return None;
    }
    Some(error.to_string())
}

/// Whether session `session`'s last turn ended and nothing came after it: its transcript in `records`
/// (`sessions::records_dir`) holds no prompt or reply newer than the turn's end. One that did is forgotten.
pub fn turn_ended(dir: &Path, records: &Path, session: &str) -> bool {
    if !is_session_id(session) {
        return false;
    }
    let path = end_file(dir, session);
    let Some(at) = std::fs::read_to_string(&path).ok().and_then(|t| t.trim().parse::<f64>().ok()) else { return false };
    if crate::sessions::active_since(&records.join(format!("{session}.jsonl")), at) {
        let _ = std::fs::remove_file(&path);
        return false;
    }
    true
}

/// Forgets session `session`'s failed turn and the end of its last turn, once Harness has started it again on another
/// account.
pub fn clear_stop(dir: &Path, session: &str) {
    if is_session_id(session) {
        let _ = std::fs::remove_file(stop_file(dir, session));
        let _ = std::fs::remove_file(end_file(dir, session));
    }
}

/// The latest `shares`, written by the app's usage watcher and read by the project list.
pub static SHARES: Mutex<Vec<(String, [f64; 2])>> = Mutex::new(Vec::new());

/// One transcript's price-weighted tokens by hour (unix seconds / 3600), and how far it has been read.
#[derive(Default)]
pub struct Scan {
    offset: u64,
    hours: HashMap<u64, f64>,
    /// A message is written as one line per content block, each carrying the same usage, so it is counted once.
    seen: HashSet<String>,
}

/// Each project's estimated percent of its account's five-hour and weekly limits: the account's reported use, split in
/// proportion to the weighted tokens in the transcripts of each project's folders. `projects` holds each project's id,
/// account and Claude Code transcript folders; `scans` keeps what was read, so a call reads only what was written since.
// shortcut: the account's use outside Harness is spread over its projects; subtract it if the bars read high.
// shortcut: a project that changed account mid-window is counted on its current one; split by record time if accounts change often.
pub fn shares(dir: &Path, scans: &mut HashMap<PathBuf, Scan>, projects: &[(String, String, Vec<PathBuf>)]) -> Vec<(String, [f64; 2])> {
    let now = now();
    let files: Vec<Vec<PathBuf>> = projects.iter().map(|p| p.2.iter().flat_map(|f| transcripts(f, WEEK)).collect()).collect();
    // Files no longer listed are dropped.
    let mut old = std::mem::take(scans);
    for path in files.iter().flatten() {
        if !scans.contains_key(path) {
            let mut scan = old.remove(path).unwrap_or_default();
            read_new(path, &mut scan);
            scan.hours.retain(|h, _| (h + 1) * 3600 + WEEK > now);
            scans.insert(path.clone(), scan);
        }
    }
    let used = |i: usize, start: u64| -> f64 {
        files[i].iter().flat_map(|p| &scans[p].hours).filter(|(h, _)| (*h + 1) * 3600 > start).map(|(_, t)| t).sum()
    };
    projects
        .iter()
        .enumerate()
        .map(|(i, (id, account, _))| {
            let windows = windows(dir, account);
            let share = |name: &str, length: u64| {
                let Some(&(percent, resets, _)) = windows.iter().find(|w| w.2 == name && w.1 > now) else { return 0.0 };
                let start = resets.saturating_sub(length);
                let all: f64 = projects.iter().enumerate().filter(|(_, q)| q.1 == *account).map(|(j, _)| used(j, start)).sum();
                if all > 0.0 { percent * used(i, start) / all } else { 0.0 }
            };
            (id.clone(), [share("five-hour", 5 * 60 * 60), share("weekly", WEEK)])
        })
        .collect()
}

/// The transcripts in Claude Code's folder `dir`, those in `subagents` folders included, written within `max_age` seconds.
fn transcripts(dir: &Path, max_age: u64) -> Vec<PathBuf> {
    let list = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path());
    // `subagents` is Claude Code's folder for the agents a session starts with its Agent tool. Harness no longer starts
    // or shows them, but older transcripts and sessions started outside Harness still have one, and their tokens count.
    let agents = list(dir).filter(|p| p.is_dir()).flat_map(|p| list(&p.join("subagents")));
    list(dir)
        .chain(agents)
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .filter(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() < max_age))
        .collect()
}

/// Adds what was written to `path` since the last read to `scan`, reading from the start again when the file got shorter.
fn read_new(path: &Path, scan: &mut Scan) {
    if std::fs::metadata(path).map_or(0, |m| m.len()) < scan.offset {
        *scan = Scan::default();
    }
    let Scan { offset, hours, seen } = scan;
    each_new_line(path, offset, |line| {
        // Most lines carry no usage, so they skip the JSON parser.
        if has(line, b"\"usage\"") {
            if let Some((hour, id, tokens)) = assistant_tokens(line).filter(|(_, id, _)| !seen.contains(id)) {
                *hours.entry(hour).or_default() += tokens;
                seen.insert(id);
            }
        }
    });
}

fn has(line: &[u8], part: &[u8]) -> bool {
    line.windows(part.len()).any(|w| w == part)
}

/// Hands `each` every whole line written to `path` from `offset` on, moving `offset` past it.
fn each_new_line(path: &Path, offset: &mut u64, mut each: impl FnMut(&[u8])) {
    let Ok(file) = std::fs::File::open(path) else { return };
    let mut reader = BufReader::new(file);
    if reader.seek(SeekFrom::Start(*offset)).is_err() {
        return;
    }
    let mut line = Vec::new();
    // A line still being written has no newline yet; it is read whole next time.
    while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) && line.ends_with(b"\n") {
        *offset += line.len() as u64;
        each(&line);
        line.clear();
    }
}

/// One transcript as `pull_request_tokens` needs it, and how far it has been read.
#[derive(Default)]
pub struct TokenScan {
    offset: u64,
    /// By message and request id, as a message is written once per content block: the record's folder, branch,
    /// and its input, output, cache read and cache write tokens.
    messages: HashMap<String, (String, String, [u64; 4])>,
}

/// Scans by transcript path, so a poll reads only what was written since the last one.
pub type TokenScans = Mutex<HashMap<PathBuf, TokenScan>>;

/// The input, output, cache read and cache write tokens of the sessions in Claude Code's folders `dirs` that worked
/// on `branch` of the repository at `repo`: every message of the sessions `sessions` (the queue workers Harness started
/// on the branch, by session id), and every message written on that branch in the repository or in one of its working
/// trees under `trees`. Not by a working tree's path: a slot of the pool serves one branch after another.
pub fn pull_request_tokens(scans: &TokenScans, dirs: &[PathBuf], repo: &str, branch: &str, trees: &str, sessions: &[String]) -> Result<[u64; 4], String> {
    let under = |p: &str, root: &str| p == root || p.strip_prefix(root).is_some_and(|r| r.starts_with('/'));
    let mut scans = scans.lock().map_err(|e| e.to_string())?;
    let mut counted: HashMap<&str, [u64; 4]> = HashMap::new();
    let paths: HashSet<PathBuf> = dirs.iter().flat_map(|d| transcripts(d, u64::MAX)).collect();
    for path in &paths {
        let scan = scans.entry(path.clone()).or_default();
        if std::fs::metadata(path).map_or(0, |m| m.len()) < scan.offset {
            *scan = TokenScan::default();
        }
        let TokenScan { offset, messages } = scan;
        each_new_line(path, offset, |line| read_tokens(line, messages));
    }
    for path in &paths {
        let tied = session_of(path).is_some_and(|s| sessions.iter().any(|t| t == s));
        for (id, (cwd, b, tokens)) in &scans[path].messages {
            if tied || (b == branch && (under(cwd, repo) || under(cwd, trees))) {
                counted.insert(id, *tokens);
            }
        }
    }
    Ok(counted.values().fold([0; 4], |a, t| std::array::from_fn(|i| a[i] + t[i])))
}

/// The session a transcript belongs to: its name, or for one in a `subagents` folder (`<session>/subagents/<agent>.jsonl`,
/// from an older transcript or a session started outside Harness) its session's.
fn session_of(path: &Path) -> Option<&str> {
    let parent = path.parent()?;
    // `subagents` is Claude Code's folder for the agents a session starts with its Agent tool.
    let file = if parent.file_name()? == "subagents" { parent.parent()? } else { path };
    file.file_stem()?.to_str()
}

/// Adds one transcript line to a `TokenScan`'s messages.
fn read_tokens(line: &[u8], messages: &mut HashMap<String, (String, String, [u64; 4])>) {
    // Most lines carry no usage, so they skip the JSON parser.
    if !has(line, b"\"usage\"") {
        return;
    }
    let Ok(v) = serde_json::from_slice::<Value>(line) else { return };
    let usage = &v["message"]["usage"];
    let (true, Some(id)) = (v["type"] == "assistant" && usage.is_object(), v["message"]["id"].as_str()) else { return };
    let n = |k: &str| usage[k].as_u64().unwrap_or(0);
    let tokens = [n("input_tokens"), n("output_tokens"), n("cache_read_input_tokens"), n("cache_creation_input_tokens")];
    let key = format!("{id}/{}", v["requestId"].as_str().unwrap_or_default());
    let cwd = v["cwd"].as_str().unwrap_or_default();
    messages.insert(key, (cwd.to_string(), v["gitBranch"].as_str().unwrap_or_default().to_string(), tokens));
}

/// The hour, message id and price-weighted tokens of an assistant record.
fn assistant_tokens(line: &[u8]) -> Option<(u64, String, f64)> {
    let v: Value = serde_json::from_slice(line).ok()?;
    if v["type"] != "assistant" {
        return None;
    }
    let usage = &v["message"]["usage"];
    let n = |k: &str| usage[k].as_f64().unwrap_or(0.0);
    // shortcut: every model is weighted alike, by its ratios of input, cache and output prices; use each model's prices if projects run on different models.
    let tokens = n("input_tokens") + 1.25 * n("cache_creation_input_tokens") + 0.1 * n("cache_read_input_tokens") + 5.0 * n("output_tokens");
    Some((hour(v["timestamp"].as_str()?)?, v["message"]["id"].as_str()?.to_string(), tokens))
}

/// The unix hour of a UTC time such as `2026-12-06T12:34:56.789Z`.
fn hour(t: &str) -> Option<u64> {
    u64::try_from(crate::sessions::unix_secs(t)? as i64 / 3600).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, cwd: &str, branch: &str, output: u64) -> String {
        json!({"type": "assistant", "cwd": cwd, "gitBranch": branch, "requestId": "r", "message": {"id": id, "usage": {"output_tokens": output}}}).to_string() + "\n"
    }

    #[test]
    fn a_rate_limit_event_is_recorded_as_windows_reads_it() {
        let dir = std::env::temp_dir().join(format!("harness-usage-event-{}", std::process::id()));
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.12,"resetsAt":1797141600,"status":"allowed"},"seven_day":{"utilization":0.64,"resetsAt":1797505200,"status":"allowed"}}},"session_id":"s"}"#;
        let (five, seven) = from_rate_limit_event(&serde_json::from_str(line).unwrap()).unwrap();
        super::record(&dir, "work", five, seven);
        assert_eq!(windows(&dir, "work"), vec![(12.0, 1797141600, "five-hour"), (64.0, 1797505200, "weekly")]);
        // A window the event leaves out is left out of the file.
        let (five, seven) = from_rate_limit_event(&json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"seven_day": {"utilization": 0.5, "resetsAt": 9}}}})).unwrap();
        super::record(&dir, "work", five, seven);
        assert_eq!(windows(&dir, "work"), vec![(50.0, 9, "weekly")]);
        super::record(&dir, "../x", None, None);
        assert!(!dir.with_file_name("x.json").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sessions_that_used_one_slot_count_toward_their_own_branch_only() {
        let dir = std::env::temp_dir().join(format!("harness-usage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let slot = "/h/harness-harness/worktrees/repo/agent-1";
        // The first worker's last message ran after its slot was released (detached), so only its session ties it to "a".
        let first = record("m1", slot, "a", 10) + &record("m2", slot, "", 1);
        std::fs::write(dir.join("s1.jsonl"), first).unwrap();
        std::fs::write(dir.join("s2.jsonl"), record("m3", slot, "b", 100)).unwrap();
        let scans = TokenScans::default();
        let count = |branch: &str, session: &str| {
            pull_request_tokens(&scans, &[dir.clone()], "/repo", branch, "/h/harness-harness/worktrees/repo", &[session.to_string()]).unwrap()[1]
        };
        assert_eq!(count("a", "s1"), 11);
        assert_eq!(count("b", "s2"), 100);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_hooks_run_harness_command_next_to_the_app_and_the_app_itself_without_it() {
        let folder = std::env::temp_dir().join(format!("harness-usage-hook-binary-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let app = folder.join("harness");
        assert_eq!(hook_binary(app.clone()), app);
        std::fs::write(folder.join("harness-command"), "").unwrap();
        assert_eq!(hook_binary(app), folder.join("harness-command"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn settings_make_one_binary_the_status_line_and_every_hook_of_the_folder() {
        let text = settings(Path::new("/tmp/usage dir")).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        let exe = crate::tmux::shell_quote(&hook_binary(std::env::current_exe().unwrap()).to_string_lossy());
        let dir = crate::tmux::shell_quote("/tmp/usage dir");
        assert_eq!(v["statusLine"]["command"], format!("{exe} statusline {dir}"));
        assert_eq!(v["hooks"]["StopFailure"][0]["hooks"][0]["command"], format!("{exe} limit-hit {dir}"));
        assert_eq!(v["hooks"]["StopFailure"][1]["hooks"][0]["command"], format!("{exe} stop-failure {dir}"));
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], format!("{exe} turn-end {dir}"));
        assert_eq!(v["sandbox"]["network"]["allowUnixSockets"], json!(crate::secrets::socket_paths()));
    }

    /// A fresh folder for one `harness` run: `usage` is the folder Claude Code passes, the rest is the session's.
    fn case(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("harness-usage-run-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("usage")).unwrap();
        folder
    }

    /// Runs `harness <what> <folder>/usage` as Claude Code does, in another process (`run` reads its standard input):
    /// this test binary again, in `folder`, with `stdin` as its input, `account` as `HARNESS_ACCOUNT`, and `HOME` and
    /// `CLAUDE_CONFIG_DIR` inside `folder`. Returns its exit code.
    fn harness(folder: &Path, what: &str, account: Option<&str>, stdin: &[u8]) -> i32 {
        harness_as(folder, what, account, None, stdin)
    }

    /// `harness`, with `kind` as the session's account kind (`accounts::KIND_VAR`).
    fn harness_as(folder: &Path, what: &str, account: Option<&str>, kind: Option<&str>, stdin: &[u8]) -> i32 {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args(["usage::tests::run_in_child", "--exact", "--ignored", "--nocapture", "--quiet"])
            .current_dir(folder)
            .env("HARNESS_TEST_RUN", what)
            .env("HARNESS_TEST_DIR", folder.join("usage"))
            .env("HOME", folder.join("home"))
            .env("CLAUDE_CONFIG_DIR", folder.join("config"))
            .env_remove("HARNESS_ACCOUNT")
            .env_remove(crate::accounts::KIND_VAR)
            .stdin(Stdio::piped())
            .stdout(Stdio::null());
        if let Some(a) = account {
            c.env("HARNESS_ACCOUNT", a);
        }
        if let Some(k) = kind {
            c.env(crate::accounts::KIND_VAR, k);
        }
        let mut child = c.spawn().unwrap();
        child.stdin.take().unwrap().write_all(stdin).unwrap();
        child.wait().unwrap().code().unwrap()
    }

    /// The other side of `harness`: does nothing in a plain test run. A hook goes through `dispatch`, as in both
    /// binaries; a name that is no hook goes to `run` directly, which `dispatch` never does.
    #[test]
    #[ignore = "run by `harness` in a child process"]
    fn run_in_child() {
        let (Ok(what), Ok(dir)) = (std::env::var("HARNESS_TEST_RUN"), std::env::var("HARNESS_TEST_DIR")) else { return };
        let code = crate::dispatch(&[what.clone(), dir.clone()]).unwrap_or_else(|| run(&what, Path::new(&dir)));
        std::process::exit(code);
    }

    fn read(path: PathBuf) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    #[test]
    fn limit_hit_marks_the_account_limited_until_its_most_used_open_window_resets() {
        let folder = case("limit-hit");
        let dir = folder.join("usage");
        let later = now() + 1000;
        super::record(&dir, "work", Some(json!({"used_percentage": 30.0, "resets_at": later})), Some(json!({"used_percentage": 80.0, "resets_at": later + 500})));
        assert_eq!(harness(&folder, "limit-hit", Some("work"), b""), 0);
        assert_eq!(read(dir.join("work.hit")), Some((later + 500).to_string()));
        // A window that has reset already does not count, however used.
        super::record(&dir, "work", Some(json!({"used_percentage": 99.0, "resets_at": 1})), Some(json!({"used_percentage": 20.0, "resets_at": later})));
        assert_eq!(harness(&folder, "limit-hit", Some("work"), b"ignored"), 0);
        assert_eq!(read(dir.join("work.hit")), Some(later.to_string()));
        // No window known: five hours from now.
        let before = now();
        assert_eq!(harness(&folder, "limit-hit", Some("new"), b""), 0);
        let until: u64 = read(dir.join("new.hit")).unwrap().parse().unwrap();
        assert!((before + UNKNOWN_RESET..=now() + UNKNOWN_RESET).contains(&until), "{until}");
        // No account, or a name the app cannot have given: nothing is written.
        assert_eq!(harness(&folder, "limit-hit", None, b""), 0);
        assert_eq!(harness(&folder, "limit-hit", Some("../x"), b""), 0);
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        files.sort();
        assert_eq!(files, ["new.hit", "work.hit", "work.json"]);
        assert!(!folder.join("x.hit").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn limited_until_counts_a_window_at_or_over_the_threshold_it_is_given() {
        let dir = case("threshold").join("usage");
        let later = now() + 1000;
        super::record(&dir, "work", Some(json!({"used_percentage": 96.0, "resets_at": later})), Some(json!({"used_percentage": 40.0, "resets_at": later + 500})));
        assert_eq!(limited_until(&dir, "work", now(), HARD_LIMIT), None);
        assert_eq!(limited_until(&dir, "work", now(), 96.0), Some(later));
        assert_eq!(limited_until(&dir, "work", now(), 95.0), Some(later));
        assert_eq!(limited_until(&dir, "work", now(), 30.0), Some(later + 500));
        // A window that has reset already does not count.
        assert_eq!(limited_until(&dir, "work", later, 30.0), Some(later + 500));
        assert_eq!(limited_until(&dir, "work", later + 500, 1.0), None);
    }

    #[test]
    fn turn_end_writes_the_time_the_sessions_turn_ended_apart_from_its_failures() {
        let folder = case("turn-end");
        let usage = folder.join("usage");
        let end = |input: &[u8]| harness(&folder, "turn-end", None, input);
        let before = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        assert_eq!(end(json!({"session_id": "abc-123"}).to_string().as_bytes()), 0);
        let after = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        let at: f64 = read(usage.join("ends/abc-123")).unwrap().parse().unwrap();
        assert!(before <= at && at <= after, "{at}");
        assert!(!usage.join("stops").exists(), "a turn's end is not a failure");
        // A session id that cannot be Claude Code's, or input that is not JSON: nothing is written.
        assert_eq!(end(json!({"session_id": "../x"}).to_string().as_bytes()), 0);
        assert_eq!(end(b"{not json"), 0);
        let files: Vec<_> = std::fs::read_dir(usage.join("ends")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        assert_eq!(files, ["abc-123"]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn stop_failure_writes_the_time_and_error_type_of_the_sessions_failed_turn() {
        let folder = case("stop-failure");
        let stops = folder.join("usage/stops");
        let fail = |session: Value, error: Value| harness(&folder, "stop-failure", None, json!({"session_id": session, "error": error}).to_string().as_bytes());
        let before = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        assert_eq!(fail(json!("abc-123"), json!("rate_limit")), 0);
        let after = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        let text = read(stops.join("abc-123")).unwrap();
        let (at, error) = text.split_once(' ').unwrap();
        let at: f64 = at.parse().unwrap();
        assert!(before <= at && at <= after, "{text}");
        assert_eq!(error, "rate_limit");
        // An error type that is empty, missing, too long or has spaces in it is written as `unknown`.
        let forty = "e".repeat(40);
        for (error, written) in [(json!(""), "unknown"), (json!(null), "unknown"), (json!("server error"), "unknown"), (json!(format!("{forty}e")), "unknown"), (json!(forty), forty.as_str())] {
            assert_eq!(fail(json!("s"), error.clone()), 0);
            assert_eq!(read(stops.join("s")).unwrap().split_once(' ').unwrap().1, written, "{error}");
        }
        // A session id that cannot be Claude Code's, or input that is not JSON: nothing is written.
        assert_eq!(fail(json!("../x"), json!("rate_limit")), 0);
        assert_eq!(fail(json!(5), json!("rate_limit")), 0);
        assert_eq!(harness(&folder, "stop-failure", None, b"{not json"), 0);
        let mut files: Vec<_> = std::fs::read_dir(&stops).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        files.sort();
        assert_eq!(files, ["abc-123", "s"]);
        assert_eq!(std::fs::read_dir(folder.join("usage")).unwrap().count(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_deepseek_session_writes_no_usage_and_no_limit() {
        let folder = case("deepseek");
        let dir = folder.join("usage");
        let limits = json!({"cwd": folder, "rate_limits": {"five_hour": {"used_percentage": 1, "resets_at": 1}}}).to_string();
        assert_eq!(harness_as(&folder, "statusline", Some("ds"), Some("deepseek"), limits.as_bytes()), 0);
        assert_eq!(harness_as(&folder, "limit-hit", Some("ds"), Some("deepseek"), b""), 0);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert_eq!(limited_until(&dir, "ds", now(), HARD_LIMIT), None);
        // Any other kind is a Claude session's.
        assert_eq!(harness_as(&folder, "limit-hit", Some("ds"), Some("claude"), b""), 0);
        assert!(dir.join("ds.hit").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn statusline_records_the_two_windows_and_runs_the_users_status_line() {
        let folder = case("statusline");
        let dir = folder.join("usage");
        let input = json!({"cwd": folder, "rate_limits": {
            "five_hour": {"used_percentage": 12.5, "resets_at": 100, "extra": 1},
            "seven_day": {"used_percentage": 64, "resets_at": 200}, "other": {}}})
        .to_string();
        // With no status line of the user's, nothing runs and it succeeds.
        assert_eq!(harness(&folder, "statusline", Some("work"), input.as_bytes()), 0);
        let file: Value = serde_json::from_str(&read(dir.join("work.json")).unwrap()).unwrap();
        assert_eq!(file, json!({"five_hour": {"used_percentage": 12.5, "resets_at": 100}, "seven_day": {"used_percentage": 64, "resets_at": 200}}));
        // A window missing is written as null, a number missing too.
        let input = json!({"cwd": folder, "rate_limits": {"five_hour": {"resets_at": 7}}}).to_string();
        assert_eq!(harness(&folder, "statusline", Some("work"), input.as_bytes()), 0);
        let file: Value = serde_json::from_str(&read(dir.join("work.json")).unwrap()).unwrap();
        assert_eq!(file, json!({"five_hour": {"used_percentage": null, "resets_at": 7}, "seven_day": null}));
        // No account, a name the app cannot have given, no `rate_limits` or input that is not JSON: no usage file.
        let limits = json!({"cwd": folder, "rate_limits": {"five_hour": {"used_percentage": 1, "resets_at": 1}}}).to_string();
        assert_eq!(harness(&folder, "statusline", None, limits.as_bytes()), 0);
        assert_eq!(harness(&folder, "statusline", Some("../x"), limits.as_bytes()), 0);
        assert_eq!(harness(&folder, "statusline", Some("other"), json!({"cwd": folder}).to_string().as_bytes()), 0);
        assert_eq!(harness(&folder, "statusline", Some("other"), b"{not json"), 0);
        assert_eq!(std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>(), ["work.json"]);
        assert!(!folder.join("x.json").exists());
        // The user's status line gets the same input, whatever it is, and its exit code is the run's.
        std::fs::create_dir_all(folder.join("config")).unwrap();
        std::fs::write(folder.join("config/settings.json"), json!({"statusLine": {"type": "command", "command": "cat > got; exit 3"}}).to_string()).unwrap();
        assert_eq!(harness(&folder, "statusline", Some("work"), input.as_bytes()), 3);
        assert_eq!(read(folder.join("got")), Some(input));
        assert_eq!(harness(&folder, "anything else", None, b"{not json"), 3);
        assert_eq!(read(folder.join("got")).unwrap(), "{not json");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn statusline_records_the_sessions_context_window_size() {
        let folder = case("context-window");
        let dir = folder.join("usage");
        let line = |session: Value, size: Value| harness(&folder, "statusline", None, json!({"cwd": folder, "session_id": session, "context_window": {"context_window_size": size}}).to_string().as_bytes());
        assert_eq!(line(json!("abc-123"), json!(200000)), 0);
        assert_eq!(context_window(&dir, "abc-123"), Some(200000));
        assert_eq!(line(json!("abc-123"), json!(1000000)), 0);
        assert_eq!(context_window(&dir, "abc-123"), Some(1000000));
        // A session id that cannot be Claude Code's, or no size: nothing is written.
        assert_eq!(line(json!("../x"), json!(200000)), 0);
        assert_eq!(line(json!("s"), json!(null)), 0);
        assert_eq!(line(json!("t"), json!(0)), 0);
        let files: Vec<_> = std::fs::read_dir(dir.join("windows")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        assert_eq!(files, ["abc-123"]);
        assert_eq!(context_window(&dir, "s"), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
