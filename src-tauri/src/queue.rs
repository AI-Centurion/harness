//! A project's queue of work. Each item is the user's text and images plus a brief, which a triager writes: a short
//! `claude -p` run in the project's main folder that reads a little of the code and returns the brief as structured
//! output. Its opening (system prompt, tools, schema) is the same on every run so the prompt cache holds; all that
//! varies goes in the message, on stdin.
//!
//! Queued items then start as workers (`watch`): one `claude` per item in a tmux session of its own, up to the
//! "Agents in parallel" setting, taking projects in the order of the left-hand list (`to_start`). A worker reports by
//! writing a file whose first line is `done`, `failed` or `brief wrong`; Harness reads it, closes the worker, and
//! either removes the item (its pull request is open), puts it in Clarify with a conversation open on it (`brief wrong`),
//! or sends it back to the triager with the report.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::commands::settings::data_dir;
use crate::db::{self, QueueItem};
use crate::{accounts, home, personas, prompts, sessions, tmux, with_db, workspace, Db};

mod agent_limits;
mod agent_prs;
mod automerge_ask;
mod branch_handoff;
mod brief_files;
mod briefs;
mod bundle_prompt;
mod bundles;
mod check_pr;
mod check_worker;
mod claude_command;
mod conflicts;
mod conversation_branch;
mod conversation_move;
mod conversations;
mod delivery;
mod disk;
mod finishing;
mod folders;
mod force_start;
mod full_limits;
mod github_runs;
mod issue_report;
mod issue_sync;
mod item_checks;
mod judge;
mod list;
mod memory_gate;
mod merge_ready;
mod merging;
mod off_limits;
mod pr_events;
mod pr_outcome;
mod prompt_diff;
mod repo_copies;
mod report;
mod restack;
mod restart;
mod server_upkeep;
mod slots;
mod start_worker;
mod stopped;
mod taken;
mod terminal_switch;
mod to_start;
mod triage;
mod triage_finish;
mod triage_message;
mod triage_nest;
mod triage_rules;
mod unread_messages;
mod usage_records;
mod waits;
mod watch;
mod worker_files;
mod worker_prompt;
mod worker_trees;
pub use agent_limits::*;
pub(crate) use agent_prs::*;
use automerge_ask::*;
use branch_handoff::*;
pub use brief_files::*;
use briefs::*;
use bundle_prompt::*;
use bundles::*;
use check_pr::*;
use check_worker::*;
use claude_command::*;
use conflicts::*;
use conversation_branch::*;
use conversation_move::*;
pub use conversations::*;
pub use delivery::*;
use disk::*;
pub use finishing::*;
use folders::*;
pub use force_start::*;
pub use full_limits::*;
pub use github_runs::*;
pub use issue_report::*;
pub(crate) use issue_sync::*;
use item_checks::*;
pub use judge::*;
pub use list::*;
use memory_gate::*;
pub(crate) use merge_ready::*;
use merging::*;
pub use off_limits::*;
use pr_events::*;
use pr_outcome::*;
pub use prompt_diff::*;
use report::*;
use restack::*;
use restart::*;
use server_upkeep::*;
pub use slots::*;
use start_worker::*;
use stopped::*;
pub use taken::*;
pub use terminal_switch::*;
pub use to_start::*;
pub use triage::*;
use triage_finish::*;
use triage_message::*;
use triage_nest::*;
use triage_rules::*;
use unread_messages::*;
pub use usage_records::*;
pub use waits::*;
pub use watch::*;
pub use worker_files::*;
use worker_prompt::*;
use worker_trees::*;

pub(crate) use harness_core::queue::{
    clean_pools, holder, is_code_quality, move_item, pool_size, take_slot_for, worker_checkout,
    SlotHooks, CODE_QUALITY, TREES_MAX, TREES_MIN, WORKING_TREES_TOTAL,
};

pub const SIZES: &[&str] = &["paper cut", "small", "large", "x-large"];
pub const CATEGORIES: &[&str] = &["bug", "feature", "chore"];
/// How much of the triager's newest step a row shows.
const STEP_CHARS: usize = 60;

/// The address a queue item's number is linked to, followed by its id; App.tsx `openTerminalLink` opens the item on a
/// click. It stays http(s) because the terminal drops links in other schemes.
pub(crate) const QUEUE_LINK: &str = "https://harness.invalid/queue/";

/// The rule every queue worker and conversation gets: queue item numbers are links that open the item in Harness.
fn queue_link_rules() -> String {
    prompts::fill(
        prompts::text(include_str!("../../prompts/queue-links.md")),
        &[("queue", QUEUE_LINK)],
    )
}

/// Every worker's instructions after the project's own; the same on every start, so the prompt cache holds.
const WORKER_RULES: &str = prompts::text(include_str!("../../prompts/worker.md"));

/// Where an item Harness adds for a pull request's failed checks or conflicts goes in its project's queue (in position
/// order, each item's position and whether it is such an item): below the run of them at the top, above everything
/// else.
fn front_position(items: &[(i64, bool)]) -> i64 {
    items
        .iter()
        .find(|(_, front)| !front)
        .or(items.last())
        .map_or(1, |&(p, front)| if front { p + 1 } else { p })
}

#[cfg(test)]
mod tests;
