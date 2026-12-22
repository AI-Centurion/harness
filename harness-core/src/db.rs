//! All database access. Plain functions over a `rusqlite::Connection`, no Tauri,
//! so a later daemon can use this module directly.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

mod account_usage;
mod agent_prs;
mod agents;
mod archive;
mod bundles;
mod checks;
mod command_runs;
mod contexts;
mod events;
mod finished_days;
mod finished_hours;
mod finishing;
mod github_runs;
mod hidden_projects;
mod issue_links;
mod issue_views;
mod jira_projects;
mod lookups;
mod merged_prs;
mod metric_items;
mod metrics;
mod migrations;
mod pending_moves;
mod project_keys;
mod project_rows;
mod projects;
mod prompt_sizes;
mod push;
mod quality;
mod queue_add;
mod queue_item;
mod queue_order;
mod queue_rows;
mod servers;
mod settings;
mod slack;
mod slack_messages;
mod slack_reactions;
mod summary_lines;
mod system_runs;
mod timer_runs;
mod timers;
mod times;
mod triage;
mod usage_rows;
mod verdicts;
mod work;
mod worker_state;
pub use account_usage::*;
pub use agent_prs::*;
pub use agents::*;
pub use archive::*;
pub use bundles::*;
pub use checks::*;
pub use command_runs::*;
pub use contexts::*;
pub use events::*;
pub use finished_days::*;
pub use finished_hours::*;
pub use finishing::*;
pub use github_runs::*;
pub use hidden_projects::*;
pub use issue_links::*;
pub use issue_views::*;
pub use jira_projects::*;
pub use lookups::*;
pub use merged_prs::*;
pub use metric_items::*;
pub use metrics::*;
use migrations::*;
pub use pending_moves::*;
pub use project_keys::*;
use project_rows::*;
pub use projects::*;
pub use prompt_sizes::*;
pub use push::*;
pub use quality::*;
pub use queue_add::*;
pub use queue_item::*;
pub use queue_order::*;
use queue_rows::*;
pub use servers::*;
pub use settings::*;
pub use slack::*;
pub use slack_messages::*;
pub use slack_reactions::*;
pub use summary_lines::*;
pub use system_runs::*;
pub use timer_runs::*;
pub use timers::*;
pub use times::*;
pub use triage::*;
pub use usage_rows::*;
pub use verdicts::*;
pub use work::*;
pub use worker_state::*;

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
    let mut conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(err)?;
    conn.busy_timeout(LOCK_WAIT).map_err(err)?;
    migrate(&mut conn)?;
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
