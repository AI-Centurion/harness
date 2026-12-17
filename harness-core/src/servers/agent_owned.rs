//! The servers agents start for themselves (`harness server` without `--user-facing`), stopped once their agent ends.

use std::path::PathBuf;

use rusqlite::Connection;

use super::end;
use crate::{db, with_db, Db};

/// The servers agents started for themselves whose agent has ended: those whose item `has_agent` says has none, and
/// those with no item recorded.
pub fn agent_servers_to_stop(conn: &Connection, has_agent: impl Fn(i64) -> bool) -> Result<Vec<db::Server>, String> {
    Ok(db::agent_servers(conn)?.into_iter().filter(|s| !s.item_id.is_some_and(&has_agent)).collect())
}

/// Stops and deletes each server an agent started for itself whose item has no agent now (`agent_servers_to_stop`),
/// under the home folder `home` gives. The database is not held while a server ends, which may take seconds.
pub fn stop_agent_servers(db: &Db, home: impl FnOnce() -> Result<PathBuf, String>, has_agent: impl Fn(i64) -> bool) -> Result<(), String> {
    let to_stop = with_db(db, |c| agent_servers_to_stop(c, has_agent))?;
    if to_stop.is_empty() {
        return Ok(());
    }
    let home = home()?;
    for server in to_stop {
        end(&home, &server)?;
        with_db(db, |c| db::delete_server(c, server.id))?;
    }
    Ok(())
}
