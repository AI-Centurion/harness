//! The folder each agent keeps its temporary files in, `~/harness-harness/temporary/<agent name>` (prompts/agent-name.md
//! tells it so), and deleting those of agents that are done. No Tauri.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::{Duration, NaiveDateTime};

use crate::git::{open_files, runs_in};

/// The hour of the night from which the folders are cleaned.
const HOUR: i64 = 3;

/// The folder under `home` holding every agent's temporary folder.
pub fn root(home: &Path) -> PathBuf {
    crate::harness_folder(home).join("temporary")
}

/// The night the folders are to be cleaned for now, local time (`night`).
pub fn current_night() -> String {
    night(chrono::Local::now().naive_local())
}

/// The last night to have come by `now`, named by the date of its morning: `2026-12-25` from 3:00 that day until 3:00
/// the next.
fn night(now: NaiveDateTime) -> String {
    (now - Duration::hours(HOUR)).date().to_string()
}

/// Deletes what is in the temporary folder under `home`, but for the folders of `agents` and what a program has open.
/// Returns a line for each that failed to go, or one when the open files could not be listed, with nothing deleted.
pub fn clean(home: &Path, agents: &HashSet<String>) -> Vec<String> {
    let open = match open_files() {
        Ok(open) => open,
        Err(e) => return vec![format!("Did not clean the temporary folders, as the open files could not be listed: {e}")],
    };
    let entries = std::fs::read_dir(root(home)).into_iter().flatten().flatten();
    let done = entries.filter(|e| !agents.contains(&*e.file_name().to_string_lossy())).map(|e| e.path()).filter(|p| !runs_in(&open, p));
    done.filter_map(|path| remove(&path).err().map(|e| format!("Could not delete {}: {e}", path.display()))).collect()
}

/// Deletes the folder, file or link `path`; what a link leads to stays.
fn remove(path: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path)?.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) }
}

#[cfg(test)]
mod tests;
