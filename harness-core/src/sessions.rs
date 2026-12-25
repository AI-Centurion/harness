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

mod session;
mod list;
mod files;
mod token_usage;
mod intent;
mod turn_state;
mod entries;
mod transcript_log;
mod line_scan;
mod artifacts;
mod log_lines;
mod message_text;
mod background;
mod background_commands;
mod unread;
mod panes;
mod last_answer;
mod conversation_text;
pub use session::*;
pub use list::*;
pub use files::*;
pub use token_usage::*;
pub use intent::*;
pub use turn_state::*;
pub use entries::*;
pub use transcript_log::*;
use line_scan::*;
pub use artifacts::*;
use log_lines::*;
use message_text::*;
pub use background::*;
pub use background_commands::*;
pub use unread::*;
pub use panes::*;
pub use last_answer::*;
pub use conversation_text::*;

#[cfg(test)]
mod tests;
