//! Each session's last failed turn, last turn end, compaction start and context window size.

use super::*;

/// Claude Code's session ids are UUIDs; nothing else names a file.
pub(super) fn is_session_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub(super) fn stop_file(dir: &Path, session: &str) -> PathBuf {
    dir.join("stops").join(session)
}

pub(super) fn end_file(dir: &Path, session: &str) -> PathBuf {
    dir.join("ends").join(session)
}

pub(super) fn compact_file(dir: &Path, session: &str) -> PathBuf {
    dir.join("compacts").join(session)
}

/// How long a compaction shows as running at most, so one whose process died does not show forever.
pub const COMPACT_LIMIT: f64 = 600.0;

pub(super) fn window_file(dir: &Path, session: &str) -> PathBuf {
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
    std::fs::read_to_string(window_file(dir, session))
        .ok()?
        .trim()
        .parse()
        .ok()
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
    let Some(at) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| t.trim().parse::<f64>().ok())
    else {
        return false;
    };
    if crate::sessions::active_since(&records.join(format!("{session}.jsonl")), at) {
        let _ = std::fs::remove_file(&path);
        return false;
    }
    true
}

/// Whether Claude Code is compacting session `session`'s conversation: the `PreCompact` hook recorded a start less
/// than `COMPACT_LIMIT` ago, and its transcript in `records` (`sessions::records_dir`) shows no end of it since
/// (`sessions::compaction_over`). One that ended is forgotten.
pub fn compacting(dir: &Path, records: &Path, session: &str) -> bool {
    if !is_session_id(session) {
        return false;
    }
    let path = compact_file(dir, session);
    let Some(at) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| t.trim().parse::<f64>().ok())
    else {
        return false;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    if now - at > COMPACT_LIMIT
        || crate::sessions::compaction_over(&records.join(format!("{session}.jsonl")), at)
    {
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
