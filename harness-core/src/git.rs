//! Working trees, branches and open pull requests of the git repository at a folder. No Tauri.

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;

mod branch_cleanup;
mod branch_diff;
mod checks;
mod clone;
mod diff_parse;
mod fetch_cache;
mod file_image;
mod github_blob;
mod issues;
mod merged;
mod merged_changes;
mod pool_upkeep;
mod pools;
mod pr_actions;
mod pr_diff;
mod pr_files;
mod pull_requests;
mod rate_limit;
mod remote_names;
mod repo;
mod repo_search;
mod run;
mod shallow_copy;
mod stashes;
mod sweep;
mod take_slot;
mod trees;
mod triage_copy;
use branch_cleanup::*;
pub use branch_diff::*;
pub use checks::*;
pub use clone::*;
pub use diff_parse::*;
use fetch_cache::*;
pub use file_image::*;
pub use github_blob::*;
pub use issues::*;
pub use merged::*;
pub use merged_changes::*;
pub use pool_upkeep::*;
pub use pools::*;
pub use pr_actions::*;
pub use pr_diff::*;
pub use pr_files::*;
pub use pull_requests::*;
use rate_limit::*;
pub use remote_names::*;
pub use repo::*;
pub use repo_search::*;
pub use run::*;
pub use shallow_copy::*;
pub use stashes::*;
pub use sweep::*;
pub use take_slot::*;
pub use trees::*;
pub use triage_copy::*;

/// `p` with symbolic links resolved (on macOS /var is /private/var), or as given if it does not exist.
pub fn real(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

mod caches;
pub use caches::caches_root;

#[cfg(test)]
mod tests;
