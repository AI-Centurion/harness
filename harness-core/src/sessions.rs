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

mod artifacts;
mod background;
mod conversation_text;
mod entries;
mod files;
mod intent;
mod last_answer;
mod line_scan;
mod list;
mod log_lines;
mod message_text;
mod panes;
mod session;
mod token_usage;
mod transcript_log;
mod turn_state;
mod unread;
pub use artifacts::*;
pub use background::*;
pub use conversation_text::*;
pub use entries::*;
pub use files::*;
pub use intent::*;
pub use last_answer::*;
use line_scan::*;
pub use list::*;
use log_lines::*;
use message_text::*;
pub use panes::*;
pub use session::*;
pub use token_usage::*;
pub use transcript_log::*;
pub use turn_state::*;
pub use unread::*;

#[cfg(test)]
mod tests;
