//! What each command an agent ran cost this Mac (command_runs.rs), and the disk space the build folders take each
//! night (folder_sizes.rs): what says which commands to move to GitHub (commands_for_github.rs), and which of those
//! were proposed.

use super::*;
use crate::command_runs::FinishedCommand;
use crate::folder_sizes::FolderSize;

/// How many days both records are kept.
const KEPT_DAYS: u32 = 30;

/// Saves `run`, which ran in a working tree of `repository` (`owner/name`) at `commit`, where known.
pub fn add_command_run(
    conn: &Connection,
    run: &FinishedCommand,
    repository: Option<&str>,
    commit: Option<&str>,
) -> Result<(), String> {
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
    for (table, time) in [
        ("command_runs", "started_at"),
        ("folder_sizes", "measured_at"),
    ] {
        let sql = format!("DELETE FROM {table} WHERE {time} < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{KEPT_DAYS} days')");
        conn.execute(&sql, []).map_err(err)?;
    }
    Ok(())
}

/// A recorded run of a command in a working tree of `repository` (`owner/name`).
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedRun {
    pub repository: String,
    pub command: String,
    pub seconds: f64,
    pub processor_seconds: Option<f64>,
    pub written_bytes: Option<u64>,
}

/// What the evaluation of commands reads: the runs, and the folder sizes of the last night they were measured.
#[derive(Debug, Clone, Default)]
pub struct CommandRecords {
    pub runs: Vec<RecordedRun>,
    pub folders: Vec<FolderSize>,
}

/// The runs of the last `days` days whose repository is known, and the last night's folder sizes.
pub fn command_records(conn: &Connection, days: u32) -> Result<CommandRecords, String> {
    let mut runs = conn
        .prepare(
            "SELECT repository, command, seconds, processor_seconds, written_bytes FROM command_runs
             WHERE repository IS NOT NULL AND started_at >= strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?1)",
        )
        .map_err(err)?;
    let runs = runs
        .query_map([format!("-{days} days")], |r| {
            Ok(RecordedRun {
                repository: r.get(0)?,
                command: r.get(1)?,
                seconds: r.get(2)?,
                processor_seconds: r.get(3)?,
                written_bytes: r.get::<_, Option<i64>>(4)?.map(|b| b as u64),
            })
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut folders = conn
        .prepare("SELECT folder, repository, bytes FROM folder_sizes WHERE date(measured_at) = (SELECT date(MAX(measured_at)) FROM folder_sizes)")
        .map_err(err)?;
    let folders = folders
        .query_map([], |r| {
            Ok(FolderSize {
                folder: r.get::<_, String>(0)?.into(),
                repository: r.get(1)?,
                bytes: r.get::<_, i64>(2)? as u64,
            })
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    Ok(CommandRecords { runs, folders })
}

/// Records that moving `repository`'s `command_kind` to GitHub is proposed now; false when it was before, so that one
/// the user discarded does not come back.
pub fn claim_github_proposal(
    conn: &Connection,
    repository: &str,
    command_kind: &str,
) -> Result<bool, String> {
    let sql = format!("INSERT OR IGNORE INTO github_command_proposals (repository, command_kind, proposed_at) VALUES (?1, ?2, {NOW})");
    conn.execute(&sql, [repository, command_kind])
        .map(|added| added == 1)
        .map_err(err)
}
