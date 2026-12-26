//! The Postgres database an agent made for a server (`harness server --database <name>`), dropped when the server is
//! stopped. Only a name that starts with `PREFIX` is taken, so that a slip cannot drop a project's own database.

use std::path::Path;

use rusqlite::Connection;

use super::Launch;
use crate::db;

/// How the name of every database Harness may drop starts.
const PREFIX: &str = "preview_";

/// The longest a Postgres name may be.
const MAX_NAME_BYTES: usize = 63;

/// Checks that Harness may drop the database `name`: it starts with `PREFIX`, and is otherwise lower-case letters,
/// digits and underscores.
pub(super) fn check_name(name: &str) -> Result<(), String> {
    let rest = name.strip_prefix(PREFIX).unwrap_or_default();
    let plain = rest.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if rest.is_empty() || !plain || name.len() > MAX_NAME_BYTES {
        return Err(format!("Harness does not take \"{name}\" as a preview's database, as it drops the database with the server: make a copy named {PREFIX} and then lower-case letters, digits and underscores, up to {MAX_NAME_BYTES} characters in all."));
    }
    Ok(())
}

/// The database of the server `launch` starts: the one it names, else that of `old`, the server it replaces. Err when
/// another server has it, as it would go with whichever stops first.
pub(super) fn database_of_new_server(conn: &Connection, launch: &Launch, old: Option<&db::Server>) -> Result<Option<String>, String> {
    let Some(name) = launch.database else { return Ok(old.and_then(|o| o.database.clone())) };
    let others = db::all_servers(conn)?;
    match others.iter().find(|s| s.database.as_deref() == Some(name) && Some(s.id) != old.map(|o| o.id)) {
        Some(other) => Err(format!("The database {name} belongs to the server {}, and is dropped with it. Leave out --database to share it, or make a copy of its own.", other.name)),
        None => Ok(Some(name.to_string())),
    }
}

/// Drops the database `name` from this Mac's Postgres, closing what is still connected to it; nothing when there is
/// none called that.
pub(super) fn drop_database(name: &str) -> Result<(), String> {
    drop_with("dropdb", name)
}

/// `drop_database`, with `program` as Postgres's `dropdb`.
fn drop_with(program: &str, name: &str) -> Result<(), String> {
    check_name(name)?;
    crate::git::run(program, Path::new("/"), &["--if-exists", "--force", name]).map(drop).map_err(|e| format!("Could not drop the database {name}: {e}"))
}

#[cfg(test)]
mod tests;
