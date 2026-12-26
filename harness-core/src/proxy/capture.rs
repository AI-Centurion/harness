//! A copy of each session's first prompt, as the proxy got it and as it sent it on, for the app's Raw prompt tab.
//! Saving it may not stop a request from being relayed, so a copy that cannot be written is passed over.

use std::path::{Path, PathBuf};

use super::http::Request;

/// The folder, beside the app's database, that holds the copies: `<session>.in.json` and `<session>.out.json`.
pub const PROMPT_CAPTURES: &str = "prompt-captures";

/// Claude Code's header naming the session a request belongs to.
const SESSION_HEADER: &str = "x-claude-code-session-id";

/// The paths of session `session`'s first prompt in `captures`: as it came in, and as it was sent on.
pub fn capture_paths(captures: &Path, session: &str) -> (PathBuf, PathBuf) {
    (captures.join(format!("{session}.in.json")), captures.join(format!("{session}.out.json")))
}

/// The id of the session that sent `request`: from Claude Code's session header, or else from the body's
/// `metadata.user_id`, which ends `…session_<uuid>` or is JSON with a `session_id`. None when neither names one
/// that is safe as a file name.
pub(super) fn session_of(request: &Request) -> Option<String> {
    let header = request.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case(SESSION_HEADER)).map(|(_, v)| v.trim().to_string());
    header.or_else(|| session_in_body(&request.body)).filter(|s| is_file_safe(s))
}

fn session_in_body(body: &[u8]) -> Option<String> {
    let body = serde_json::from_slice::<serde_json::Value>(body).ok()?;
    let user = body["metadata"]["user_id"].as_str()?;
    match serde_json::from_str::<serde_json::Value>(user) {
        Ok(fields) => fields["session_id"].as_str().map(String::from),
        Err(_) => user.rsplit_once("session_").map(|(_, id)| id.to_string()),
    }
}

fn is_file_safe(session: &str) -> bool {
    !session.is_empty() && session.len() <= 100 && session.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Writes session `session`'s first prompt, `body_in` and `body_out`, to `captures`; nothing when it cannot, or when it
/// has them: a compacted conversation starts again without answers, but that is not the session's first prompt. Each
/// is written under another name first, so a reader never finds half of one.
pub fn save_capture(captures: &Path, session: &str, body_in: &[u8], body_out: &[u8]) {
    let (path_in, path_out) = capture_paths(captures, session);
    if path_out.exists() {
        return;
    }
    let whole = |path: &Path, bytes: &[u8]| {
        let part = path.with_extension("part");
        std::fs::write(&part, bytes).and_then(|_| std::fs::rename(part, path))
    };
    let _ = std::fs::create_dir_all(captures).and_then(|_| whole(&path_in, body_in)).and_then(|_| whole(&path_out, body_out));
}
