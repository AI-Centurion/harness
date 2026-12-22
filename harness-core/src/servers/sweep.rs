//! Ending the processes and deleting the server folders no server owns: left by a row deleted while they stayed, a
//! start Harness did not finish, or anything else, so neither memory nor the servers folder fills up with them.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::leftover_processes::end_leftover_processes;
use super::{joined, remove_folder, servers_root};
use crate::command_runs::SystemProcesses;
use crate::db;

/// How long a folder without a row is left alone: a server being started has its folder for as long as its working
/// tree takes to copy before its row is written.
const STARTING_GRACE: Duration = Duration::from_secs(30 * 60);

/// Ends the processes still running from a `<project>/<name>` folder under `servers_root` that none of `servers` owns
/// and that is gone or has not changed for `STARTING_GRACE`, deletes those folders, then each project folder left empty. Files are left alone. Every failure is reported together,
/// one per line.
pub fn sweep_folders(home: &Path, servers: &[db::Server]) -> Result<(), String> {
    sweep(home, servers, STARTING_GRACE)
}

/// `sweep_folders`, leaving alone the folders changed in the last `grace`.
pub(super) fn sweep(home: &Path, servers: &[db::Server], grace: Duration) -> Result<(), String> {
    let owned = |folder: &Path| servers.iter().any(|s| Path::new(&s.folder) == folder);
    let abandoned = |folder: &Path| !owned(folder) && (!folder.exists() || unchanged_for(folder, grace));
    end_leftover_processes(&SystemProcesses, &servers_root(home), abandoned);
    let mut errors = Vec::new();
    for project in subfolders(&servers_root(home)) {
        for folder in subfolders(&project).into_iter().filter(|f| abandoned(f)) {
            errors.extend(remove_folder(home, &folder).err());
        }
        // Only an empty folder goes; one a server is being started in now is not.
        let _ = std::fs::remove_dir(&project);
    }
    joined(errors)
}

/// The folders right inside `folder`, links left out; none when it cannot be read.
fn subfolders(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect()
}

/// Whether `folder` has not changed for `grace`; false when its time cannot be read.
fn unchanged_for(folder: &Path, grace: Duration) -> bool {
    let modified = std::fs::metadata(folder).and_then(|m| m.modified());
    modified.is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age >= grace))
}
