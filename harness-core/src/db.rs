//! All database access. Plain functions over a `rusqlite::Connection`, no Tauri,
//! so a later daemon can use this module directly.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

mod projects;
mod hidden_projects;
mod system_runs;
mod migrations;
mod project_keys;
mod contexts;
mod dependabot_overrides;
mod settings;
mod agents;
mod verdicts;
mod push;
mod queue_item;
mod queue_rows;
mod queue_add;
mod archive;
mod summary_lines;
mod events;
mod usage_rows;
mod metrics;
mod metric_items;
mod lookups;
mod times;
mod triage;
mod work;
mod checks;
mod worker_state;
mod finishing;
mod queue_order;
mod project_rows;
mod runner_servers;
mod servers;
mod account_usage;
mod finished_hours;
mod finished_days;
mod prompt_sizes;
mod merged_prs;
mod quality;
mod comment_threads;
mod slack;
mod slack_messages;
mod slack_reactions;
mod slack_read;
mod agent_prs;
mod bundles;
mod issue_links;
mod issue_views;
mod jira_projects;
mod timers;
mod github_timers;
mod timer_runs;
mod pending_moves;
mod command_runs;
mod github_runs;
mod merge_requests;
mod pr_comments;
pub use projects::*;
pub use hidden_projects::*;
pub use system_runs::*;
pub use comment_threads::*;
pub use slack::*;
pub use slack_messages::*;
pub use slack_reactions::*;
pub use slack_read::*;
pub use pending_moves::*;
pub use command_runs::*;
pub use github_runs::*;
pub use merge_requests::*;
pub use pr_comments::*;
use migrations::*;
pub use project_keys::*;
pub use contexts::*;
pub use dependabot_overrides::*;
pub use settings::*;
pub use agents::*;
pub use verdicts::*;
pub use push::*;
pub use queue_item::*;
use queue_rows::*;
pub use queue_add::*;
pub use archive::*;
pub use summary_lines::*;
pub use events::*;
pub use usage_rows::*;
pub use metrics::*;
pub use metric_items::*;
pub use lookups::*;
pub use times::*;
pub use triage::*;
pub use work::*;
pub use checks::*;
pub use worker_state::*;
pub use finishing::*;
pub use queue_order::*;
pub use runner_servers::*;
pub use servers::*;
pub use account_usage::*;
pub use finished_hours::*;
pub use finished_days::*;
pub use prompt_sizes::*;
pub use merged_prs::*;
pub use quality::*;
pub use agent_prs::*;
pub use bundles::*;
pub use issue_links::*;
pub use issue_views::*;
pub use jira_projects::*;
pub use timers::*;
pub use github_timers::*;
pub use timer_runs::*;
use project_rows::*;

// ISO 8601 UTC with milliseconds, e.g. 2026-12-05T14:03:07.412Z.
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

/// How long a connection waits for another's lock before it fails with "database is locked". The app and each
/// `harness` command an agent runs hold a connection of their own.
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Opens (creating if needed) the database at `path` and brings its schema up to date.
/// Pass ":memory:" for an in-memory database.
pub fn open(path: impl AsRef<Path>) -> Result<Connection, String> {
    let mut conn = Connection::open(path).map_err(err)?;
    write_ahead(&conn);
    conn.busy_timeout(LOCK_WAIT).map_err(err)?;
    migrate(&mut conn)?;
    Ok(conn)
}

/// Opens the app's existing database from outside the app (`harness queue add`), waiting for the app's writes
/// (`LOCK_WAIT`) rather than failing with "database is locked".
pub fn open_existing(path: impl AsRef<Path>) -> Result<Connection, String> {
    let mut conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(err)?;
    conn.busy_timeout(LOCK_WAIT).map_err(err)?;
    migrate(&mut conn)?;
    Ok(conn)
}

/// Opens the app's existing database to read only: nothing done with the connection can change it, and its schema is not
/// brought up to date. Fails when it is older than this program reads, as after an update Harness has not started since.
pub fn open_read_only(path: impl AsRef<Path>) -> Result<Connection, String> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(err)?;
    conn.busy_timeout(LOCK_WAIT).map_err(err)?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(err)?;
    if version < MIGRATIONS.len() as i64 {
        return Err("it is from an older version of Harness. Start Harness, which brings it up to date, then run the command again.".into());
    }
    Ok(conn)
}

/// Puts the database in write-ahead log mode, where a read never waits for a write nor a write for a read; the file
/// keeps the mode, so every later connection has it. Best effort: the switch needs a moment when no other connection
/// reads or writes, and a database that never gets one in the 5 seconds rusqlite waits by default stays as it was
/// until a later start. Called before the longer `LOCK_WAIT` is set, so a locked database is not waited for twice.
fn write_ahead(conn: &Connection) {
    if let Err(e) = conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(())) {
        eprintln!("Could not switch the database to write-ahead log mode: {e}");
    }
}

pub fn migrate(conn: &mut Connection) -> Result<(), String> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(err)?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let tx = conn.transaction().map_err(err)?;
        tx.execute_batch(sql).map_err(err)?;
        tx.pragma_update(None, "user_version", i as i64 + 1)
            .map_err(err)?;
        tx.commit().map_err(err)?;
    }
    Ok(())
}

pub fn err(e: rusqlite::Error) -> String {
    format!("Database error: {e}")
}

pub mod shared;

#[cfg(test)]
mod tests;
