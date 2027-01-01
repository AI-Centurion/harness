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
use std::process::Command;
use std::sync::{Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::db::{self, QueueItem};
use crate::commands::settings::data_dir;
use crate::{accounts, claude_answer, home, personas, prompts, sessions, tmux, with_db, workspace, Db};

mod briefs;
mod finishing;
mod taken;
mod branch_handoff;
mod repo_copies;
mod conflicts;
mod folders;
mod brief_files;
mod list;
mod merge_ready;
mod open_questions;
mod screenshot_hold;
mod agent_prs;
mod triage_rules;
mod stopped;
mod triage;
mod triage_message;
mod triage_finish;
mod automerge_ask;
mod worker_location;
mod automatic_answers;
mod github_worker;
mod github_worker_watch;
mod triage_nest;
mod bundles;
mod restack;
mod bundle_prompt;
mod shared_pr;
mod force_start;
mod agent_limits;
mod to_start;
mod waits;
mod full_limits;
mod watch;
mod memory_gate;
mod memory_hold;
mod usage_records;
mod prompt_diff;
mod worker_files;
mod prompt_size;
mod prompt_sources;
mod prompt_labels;
mod report;
mod check_worker;
mod pr_outcome;
mod check_pr;
mod pr_events;
mod pr_comments;
mod merging;
mod start_worker;
mod worker_prompt;
mod command_help;
mod worker_trees;
mod slots;
mod tidy_disk;
mod off_limits;
mod restart;
mod delivery;
mod github_runs;
mod disk;
mod terminal_switch;
mod unread_messages;
mod claude_command;
mod conversations;
mod conversation_move;
mod issue_report;
mod conversation_branch;
mod judge;
mod leftover_work;
mod server_upkeep;
mod item_checks;
mod stale_checks_tickets;
mod issue_sync;
use briefs::*;
pub use finishing::*;
pub(crate) use taken::*;
use branch_handoff::*;
use conflicts::*;
use folders::*;
pub use brief_files::*;
pub use list::*;
pub(crate) use merge_ready::*;
use open_questions::*;
pub(crate) use screenshot_hold::*;
pub(crate) use agent_prs::*;
use triage_rules::*;
use stopped::*;
pub use triage::*;
use triage_message::*;
use triage_finish::*;
use automerge_ask::*;
use automatic_answers::*;
pub use worker_location::*;
use github_worker::*;
pub(crate) use github_worker::replace_runner;
use github_worker_watch::*;
use triage_nest::*;
use bundles::*;
use restack::*;
use bundle_prompt::*;
use shared_pr::*;
pub use force_start::*;
pub use agent_limits::*;
pub use to_start::*;
pub use waits::*;
pub use full_limits::*;
pub use watch::*;
use memory_gate::*;
pub use memory_hold::*;
pub use usage_records::*;
pub use prompt_diff::*;
pub use worker_files::*;
pub use prompt_size::*;
pub use prompt_sources::*;
pub use prompt_labels::*;
use report::*;
use check_worker::*;
use pr_outcome::*;
use check_pr::*;
use pr_events::*;
use pr_comments::*;
use merging::*;
use start_worker::*;
use worker_prompt::*;
use command_help::*;
use worker_trees::*;
pub use slots::*;
pub use tidy_disk::*;
pub use off_limits::*;
use restart::*;
pub use delivery::*;
pub use github_runs::*;
use disk::*;
pub use terminal_switch::*;
use unread_messages::*;
use claude_command::*;
pub use conversations::*;
use conversation_move::*;
pub use issue_report::*;
use conversation_branch::*;
pub use judge::*;
use leftover_work::*;
use server_upkeep::*;
use item_checks::*;
use stale_checks_tickets::*;
pub(crate) use issue_sync::*;

pub(crate) use harness_core::queue::{
    clean_pools, holder, is_code_quality, GITHUB_AUTO_MERGE, GITHUB_AUTO_MERGE_HELD, HARNESS_WAIT, move_item, pool_size, take_slot_for, worker_checkout, SlotHooks, SlotRequest, TREES_MAX, TREES_MIN, CODE_QUALITY,
    WORKING_TREES_TOTAL,
};

pub const SIZES: &[&str] = &["paper cut", "small", "large", "x-large"];
pub const CATEGORIES: &[&str] = &["bug", "feature", "chore"];
/// How much of the triager's newest step a row shows.
const STEP_CHARS: usize = 60;

/// The address a queue item's number is linked to, followed by its id; App.tsx `openTerminalLink` opens the item on a
/// click. It stays http(s) because the terminal drops links in other schemes.
pub(crate) const QUEUE_LINK: &str = "https://harness.invalid/queue/";

/// The rule every queue worker and conversation gets: queue item and pull request numbers are links, and a
/// queue item's opens it in Harness.
fn queue_link_rules() -> String {
    prompts::fill(prompts::text(include_str!("../../prompts/queue-links.md")), &[("queue", QUEUE_LINK)])
}

/// Every worker's instructions after the project's own; the same on every start, so the prompt cache holds.
const WORKER_RULES: &str = prompts::text(include_str!("../../prompts/worker.md"));

/// Where an item Harness adds for a pull request's failed checks or conflicts goes in its project's queue (in position
/// order, each item's position and whether it is such an item): below the run of them at the top, above everything
/// else.
fn front_position(items: &[(i64, bool)]) -> i64 {
    items.iter().find(|(_, front)| !front).or(items.last()).map_or(1, |&(p, front)| if front { p + 1 } else { p })
}

#[cfg(test)]
mod tests;
