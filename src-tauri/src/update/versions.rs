//! The versions saved in the database: last run, previous, seen in About, and the commands announced.

use super::*;

/// At start-up: when the version has changed since the last run, the one that ran then becomes the previous version.
/// On a first run there is none.
pub fn record_version(conn: &rusqlite::Connection, current: &str) -> Result<(), String> {
    let last = crate::db::get_setting(conn, LAST_RUN)?;
    if last.as_deref() == Some(current) {
        return Ok(());
    }
    if let Some(last) = last {
        crate::db::set_setting(conn, PREVIOUS, &last)?;
    }
    crate::db::set_setting(conn, LAST_RUN, current)
}

/// The names of the `harness` commands agents have been told about; None before the first run that recorded them.
pub fn announced_commands(conn: &rusqlite::Connection) -> Result<Option<Vec<String>>, String> {
    Ok(crate::db::get_setting(conn, ANNOUNCED)?.map(|s| s.lines().map(String::from).collect()))
}

/// Saves `names` as the `harness` commands agents have been told about.
pub fn set_announced_commands(conn: &rusqlite::Connection, names: &[&str]) -> Result<(), String> {
    crate::db::set_setting(conn, ANNOUNCED, &names.join("\n"))
}

/// The version that ran before this one, if any.
pub fn previous_version(conn: &rusqlite::Connection) -> Result<Option<String>, String> {
    crate::db::get_setting(conn, PREVIOUS)
}

/// The version that was running when the About dialog was last opened, if it ever was.
pub fn seen_version(conn: &rusqlite::Connection) -> Result<Option<String>, String> {
    crate::db::get_setting(conn, ABOUT_SEEN)
}

/// Saves that the About dialog was opened while `version` ran.
pub fn mark_seen(conn: &rusqlite::Connection, version: &str) -> Result<(), String> {
    crate::db::set_setting(conn, ABOUT_SEEN, version)
}
