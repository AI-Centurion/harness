//! Each Claude account's usage limits, as Claude Code reports them, in one file per account in a folder of the app's
//! data folder. The app binary itself is the status line and the `StopFailure`, `Stop` and `PreCompact` hook of every
//! Claude session it starts (`harness statusline <folder>`, `harness limit-hit <folder>`, `harness stop-failure <folder>`,
//! `harness turn-end <folder>` and `harness compact-start <folder>`, see `settings`); the account comes from the
//! session's `HARNESS_ACCOUNT` (see `tmux::set_account`). The files hold percentages and times only, in `stops` the time
//! and error type of each session's last failed turn (see `stop_failure`), in `ends` the time each session's last turn
//! ended (see `turn_ended`), and in `compacts` the time each session's last compaction started (see `compacting`).
//! No Tauri.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

mod hook_settings;
mod hooks;
mod limits;
mod session_files;
mod shares;
mod tokens;
pub use hook_settings::*;
pub use hooks::*;
pub use limits::*;
pub use session_files::*;
pub use shares::*;
pub use tokens::*;

/// How long an account counts as at its limit after a refusal when Claude Code gave no reset time: the five-hour window.
const UNKNOWN_RESET: u64 = 5 * 60 * 60;
const WEEK: u64 = 7 * 24 * 60 * 60;

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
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

#[cfg(test)]
mod tests;
