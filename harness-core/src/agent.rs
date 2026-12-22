//! Agents that run as `claude -p` with stream-json input and output, instead of in a tmux pane. Each has a folder
//! `<app data>/agents/<name>/` holding `inbox.jsonl` (what Harness sends; `tail -f` feeds it to Claude's stdin),
//! `outbox.jsonl` (Claude's stdout), `stderr.log`, and `pid` (the process group). Its handle, stored where a tmux pane
//! id goes (`queue_items.worker_pane`), is `json:<name>`.

use crate::accounts::{Kind, Login};
use claude_codes::{
    ClaudeInput, ClaudeOutput, ContentBlock, ControlRequest, ControlRequestPayload, ImageBlock,
    ImageSource, ImageSourceType, InitializeRequest, MediaType, TextBlock, ToolPermissionRequest,
};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::Duration;

mod input;
mod outbox;
mod process;
mod requests;
mod sent_messages;
mod session;
mod start;
mod tail;
pub use input::*;
pub use outbox::*;
pub use process::*;
pub use requests::*;
pub use sent_messages::*;
pub use session::{login_age, stranded};
pub use start::*;
pub use tail::*;

pub const PREFIX: &str = "json:";
/// The flags that make `claude` talk stream-json on stdin and stdout and ask Harness for permissions.
const FLAGS: &str = "-p --verbose --input-format stream-json --output-format stream-json --permission-prompt-tool stdio";

static ROOT: OnceLock<PathBuf> = OnceLock::new();
/// usage.rs's folder, which `tail` writes each session's context window size into.
static USAGE: OnceLock<PathBuf> = OnceLock::new();
/// The app's database, which `tail` saves the accounts' usage readings in.
static DB: OnceLock<PathBuf> = OnceLock::new();

/// Sets the folder the agents' folders go in, `<app data>/agents`, the usage folder, `<app data>/usage` (see
/// `commands::settings::usage_dir`), and the database. Called once at app start.
pub fn init(data: &Path) {
    let _ = ROOT.set(data.join("agents"));
    let _ = USAGE.set(data.join("usage"));
    let _ = DB.set(data.join("harness.db"));
}

pub fn is_json(handle: &str) -> bool {
    handle.starts_with(PREFIX)
}

/// The folder of agent `handle`. Handles come from the page and the phone, so the name is checked to be a plain
/// folder name.
fn dir(handle: &str) -> Result<PathBuf, String> {
    let name = handle.strip_prefix(PREFIX).filter(|n| {
        !n.is_empty()
            && n.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    });
    let name = name.ok_or("This is not an agent Harness runs.")?;
    Ok(ROOT.get().ok_or("Agents are not set up yet.")?.join(name))
}

pub fn outbox(handle: &str) -> Result<PathBuf, String> {
    Ok(dir(handle)?.join("outbox.jsonl"))
}

#[cfg(test)]
mod tests;
