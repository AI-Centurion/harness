//! What each command an agent ran cost this Mac (command_runs.rs), and the disk space the build folders take each
//! night (folder_sizes.rs): what says which commands to move to GitHub.

use super::*;
use crate::command_runs::FinishedCommand;
use crate::folder_sizes::FolderSize;

/// How many days both records are kept.
const KEPT_DAYS: u32 = 30;

/// Saves `run`, which ran in a working tree of `repository` (`owner/name`) at `commit`, where known.
pub fn add_command_run(conn: &Connection, run: &FinishedCommand, repository: Option<&str>, commit: Option<&str>) -> Result<(), String> {
    let usage = run.usage;
    conn.execute(
        "INSERT INTO command_runs (command, folder, repository, commit_hash, session_id, is_check_step, started_at, seconds,
             waited_seconds, passed, processor_seconds, peak_memory_bytes, written_bytes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, strftime('%Y-%m-%dT%H:%M:%fZ', ?7 / 1000.0, 'unixepoch'), ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            run.started.command,
            run.folder.to_string_lossy(),
            repository,
            commit,
            run.started.session,
            run.started.waited_seconds.is_some(),
            run.started.started_ms,
            run.seconds,
            run.started.waited_seconds,
            run.passed,
            usage.map(|u| u.processor_seconds),
            usage.map(|u| u.peak_memory_bytes as i64),
            usage.map(|u| u.written_bytes as i64),
        ],
    )
    .map(|_| ())
    .map_err(err)
}

/// Saves one night's `sizes`, and deletes the sizes and command runs older than `KEPT_DAYS`.
pub fn add_folder_sizes(conn: &Connection, sizes: &[FolderSize]) -> Result<(), String> {
    for size in sizes {
        conn.execute(
            &format!("INSERT INTO folder_sizes (folder, repository, bytes, measured_at) VALUES (?1, ?2, ?3, {NOW})"),
            params![size.folder.to_string_lossy(), size.repository, size.bytes as i64],
        )
        .map_err(err)?;
    }
    for (table, time) in [("command_runs", "started_at"), ("folder_sizes", "measured_at")] {
        let sql = format!("DELETE FROM {table} WHERE {time} < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{KEPT_DAYS} days')");
        conn.execute(&sql, []).map_err(err)?;
    }
    Ok(())
}
