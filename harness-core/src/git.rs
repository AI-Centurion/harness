//! Working trees, branches and open pull requests of the git repository at a folder. No Tauri.

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;

mod repo;
mod pull_requests;
mod pull_request_pages;
mod checks;
mod merge_block;
mod fetch_cache;
mod rate_limit;
mod run;
mod network_limits;
mod pr_diff;
mod diff_parse;
mod branch_diff;
mod pr_files;
mod file_image;
mod pr_actions;
mod draft_guard;
mod pr_comments;
mod merged;
mod merged_changes;
mod branch_cleanup;
mod trees;
mod pools;
mod triage_copy;
mod take_slot;
mod pool_upkeep;
mod stashes;
mod leftover_work;
mod sweep;
mod remote_names;
mod repo_search;
mod github_owners;
mod clone;
mod github_blob;
mod shallow_copy;
mod issues;
mod comment_threads;
mod description_lines;
mod description_screenshots;
mod open_question;
mod screenshots;
pub use repo::*;
pub use pull_requests::*;
pub use checks::*;
pub use merge_block::*;
use description_lines::*;
use description_screenshots::shows_or_explains;
pub use open_question::*;
pub use screenshots::*;
use fetch_cache::*;
use pull_request_pages::*;
use rate_limit::*;
pub use rate_limit::hourly_limit_used_up;
pub use run::*;
pub use network_limits::*;
pub use pr_diff::*;
pub use diff_parse::*;
pub use branch_diff::*;
pub use pr_files::*;
pub use file_image::*;
pub use pr_actions::*;
use draft_guard::refuse_draft;
pub use pr_comments::*;
pub use merged::*;
pub use merged_changes::*;
use branch_cleanup::*;
pub use trees::*;
pub use pools::*;
pub use triage_copy::*;
pub use take_slot::*;
pub use pool_upkeep::*;
pub use stashes::*;
pub use leftover_work::*;
pub use sweep::*;
pub use remote_names::*;
pub use repo_search::*;
pub use github_owners::*;
pub use clone::*;
pub use github_blob::*;
pub use shallow_copy::*;
pub use issues::*;
pub use comment_threads::{involved_items, post_comment, thread_comments};

/// `p` with symbolic links resolved (on macOS /var is /private/var), or as given if it does not exist.
pub fn real(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

mod caches;
pub use caches::{caches_root, trim_caches, CACHE_LIMIT, KEEP_AFTER_LEAVING};

#[cfg(test)]
mod tests;
