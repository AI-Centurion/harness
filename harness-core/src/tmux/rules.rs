//! The rules files and settings each started agent gets.

use super::*;

/// The `claude --model` aliases the app may pass; nothing else is ever typed after `--model`.
pub const MODELS: &[&str] = &["fable", "opus", "sonnet", "haiku"];

/// Added after the rules (and any project instructions) when a project's toggle is on Production.
pub const PRODUCTION_RULES: &str = crate::prompts::text(include_str!("../../../prompts/production.md"));

/// The rules a fresh install gives every queue worker and conversation, until the user saves their own. queue.rs adds
/// its own rules for each (branch, pull request, report), so these hold only what the user may want to change.
pub const DEFAULT_RULES: &str = crate::prompts::text(include_str!("../../../prompts/default-rules.md"));

/// How to get a secret from the user (see secrets.rs). Added to every queue worker's and conversation's rules, also
/// when the user saved rules of their own.
pub fn secrets_rules() -> String {
    crate::prompts::text(include_str!("../../../prompts/secrets.md")).to_string()
}

/// Writes `rules` to `file` in `dir`, replacing it, and returns its path; None when `rules` is
/// empty, so no file is passed to Claude Code.
pub fn write_rules(dir: &Path, file: &str, rules: &str) -> Result<Option<PathBuf>, String> {
    if rules.trim().is_empty() {
        return Ok(None);
    }
    let path = dir.join(file);
    std::fs::write(&path, rules).map_err(|e| format!("Could not save the rules file: {e}"))?;
    Ok(Some(path))
}

/// Quotes `s` as one word for a POSIX shell: inside single quotes, each `'` becomes `'\''`.
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// A title as it appears in a queue worker's branch name: lowercased, each run of other
/// characters than letters and digits turned into one `-`, no `-` at either end; `project` if
/// nothing is left.
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    match s.trim_matches('-') {
        "" => "project".into(),
        t => t.to_string(),
    }
}

/// Claude Code compacts a conversation once its context reaches this many tokens (`CLAUDE_CODE_AUTO_COMPACT_WINDOW`,
/// which beats the user's settings and `--autocompact`).
pub const AUTO_COMPACT_WINDOW: &str = "250000";
/// Above this many tokens Claude Code compacts a conversation left idle for about an hour, before its prompt cache
/// expires, so the next message does not re-send the whole context (`CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS`; 100000 is
/// the lowest it takes).
pub const IDLE_COMPACT_MIN_TOKENS: &str = "100000";
/// Every agent Harness starts gets these, on this computer and on GitHub (the `environment` of a run's launch): the compaction thresholds above, and no auto memory, so what an agent should
/// know lives in the prompts and rules Harness manages rather than in notes Claude Code writes for itself.
pub const AGENT_ENV: [(&str, &str); 3] = [
    ("CLAUDE_CODE_AUTO_COMPACT_WINDOW", AUTO_COMPACT_WINDOW),
    ("CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS", IDLE_COMPACT_MIN_TOKENS),
    ("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1"),
];
