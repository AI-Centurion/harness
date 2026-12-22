//! What the status line and the hooks record when Claude Code runs them.

use super::*;
use crate::command_runs;

/// `harness <what> <dir>`, run by Claude Code; returns the exit code.
pub fn run(what: &str, dir: &Path) -> i32 {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    let account = account();
    match what {
        "limit-hit" => {
            if let (Some(a), Some(conn)) = (account, open_db(dir)) {
                let _ = mark_limit_hit(&conn, &a);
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
        "compact-start" => {
            record_compact_start(dir, &serde_json::from_slice(&input).unwrap_or(Value::Null));
            0
        }
        "command-start" | "command-end" => {
            let files = command_runs::run_files_folder(Path::new(
                &std::env::var("HOME").unwrap_or_default(),
            ));
            let record = if what == "command-start" {
                command_runs::record_command_start
            } else {
                command_runs::record_command_end
            };
            record(
                &files,
                &serde_json::from_slice(&input).unwrap_or(Value::Null),
                now_ms(),
            );
            0
        }
        _ => {
            let data: Value = serde_json::from_slice(&input).unwrap_or(Value::Null);
            if let (Some(id), Some(size)) = (
                data["session_id"].as_str(),
                data["context_window"]["context_window_size"].as_u64(),
            ) {
                record_context_window(dir, id, size);
            }
            if let (Some(a), Some(limits)) = (account, data.get("rate_limits")) {
                if let Some(conn) = open_db(dir) {
                    let _ = record_status_line_usage(&conn, &a, limits, now_ms());
                }
            }
            users_status_line(&data, &input)
        }
    }
}

/// Refused: `account` is at its limit until its most used open window resets, or for five hours when none is known.
pub(super) fn mark_limit_hit(conn: &Connection, account: &str) -> Result<(), String> {
    let now = now();
    let open = windows(conn, account)?.into_iter().filter(|w| w.1 > now);
    let until = open
        .max_by(|x, y| x.0.total_cmp(&y.0))
        .map_or(now + UNKNOWN_RESET, |w| w.1);
    crate::db::save_limit_hit(conn, account, until)
}

/// Writes the time and error type of the failed turn the `StopFailure` hook's input `data` reports, for its session.
pub(super) fn record_failed_turn(dir: &Path, data: &Value) {
    let Some(id) = data["session_id"].as_str().filter(|id| is_session_id(id)) else {
        return;
    };
    let error = data["error"]
        .as_str()
        .filter(|e| !e.is_empty() && e.len() <= 40 && !e.contains(char::is_whitespace))
        .unwrap_or("unknown");
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    write(&stop_file(dir, id), &format!("{at} {error}"));
}

/// Writes the time the turn the `Stop` hook's input `data` reports ended, for its session. In its own folder, so a
/// turn's end never replaces a failure's record.
pub(super) fn record_turn_end(dir: &Path, data: &Value) {
    record_session_time(data, |id| end_file(dir, id));
}

/// Writes the time the compaction the `PreCompact` hook's input `data` reports started, for its session.
pub(super) fn record_compact_start(dir: &Path, data: &Value) {
    record_session_time(data, |id| compact_file(dir, id));
}

/// Writes the time now to the file `file` names for the session of hook input `data`, when its id can be Claude Code's.
fn record_session_time(data: &Value, file: impl FnOnce(&str) -> PathBuf) {
    let Some(id) = data["session_id"].as_str().filter(|id| is_session_id(id)) else {
        return;
    };
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    write(&file(id), &at.to_string());
}

/// Saves `account`'s usage from the `rate_limits` of the status line's input, as read at `read_at` (unix
/// milliseconds): only the two windows' numbers are kept.
pub(super) fn record_status_line_usage(
    conn: &Connection,
    account: &str,
    limits: &Value,
    read_at: i64,
) -> Result<(), String> {
    record(
        conn,
        account,
        window_of(limits.get("five_hour")),
        window_of(limits.get("seven_day")),
        read_at,
    )
}

/// Runs the status line the user configured, if any, with the same input, its output going straight to Claude Code:
/// `--settings` replaced it for this session. Looked up as Claude Code ranks the files, local project settings first.
// shortcut: managed settings and the user's `padding` are not read; add them if someone uses them.
pub(super) fn users_status_line(data: &Value, input: &[u8]) -> i32 {
    let cwd = data
        .get("cwd")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok());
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
        v.get("statusLine")?
            .get("command")?
            .as_str()
            .map(String::from)
    });
    let Some(command) = command else { return 0 };
    let child = Command::new("/bin/sh")
        .args(["-c", &command])
        .stdin(Stdio::piped())
        .spawn();
    let Ok(mut child) = child else { return 1 };
    if let Some(mut s) = child.stdin.take() {
        let _ = s.write_all(input);
    }
    child.wait().ok().and_then(|s| s.code()).unwrap_or(1)
}
