//! Stopping servers whose work has ended: an agent's own server (`harness server` without `--user-facing`) once its
//! agent ends, and a user-facing one once its queue item is archived, merged or not.

use std::path::PathBuf;

use rusqlite::Connection;

use super::end;
use crate::{db, with_db, Db};

/// The servers to stop now: an agent's own whose item `has_agent` says has none, or that has no item recorded, and a
/// user-facing one whose item is archived.
pub fn servers_to_stop(
    conn: &Connection,
    has_agent: impl Fn(i64) -> bool,
) -> Result<Vec<db::Server>, String> {
    let agents_ended = db::agent_servers(conn)?
        .into_iter()
        .filter(|s| !s.item_id.is_some_and(&has_agent));
    Ok(agents_ended
        .chain(db::servers_of_archived_items(conn)?)
        .collect())
}

/// Stops and deletes each server `servers_to_stop` gives, under the home folder `home` gives. The database is not held
/// while a server ends, which may take seconds. A server that fails to stop does not hold back the others: every
/// failure is reported together, one per line.
pub fn stop_ended_servers(
    db: &Db,
    home: impl FnOnce() -> Result<PathBuf, String>,
    has_agent: impl Fn(i64) -> bool,
) -> Result<(), String> {
    let to_stop = with_db(db, |c| servers_to_stop(c, has_agent))?;
    if to_stop.is_empty() {
        return Ok(());
    }
    let home = home()?;
    let errors: Vec<String> = to_stop
        .iter()
        .filter_map(|s| {
            end(&home, s)
                .and_then(|()| with_db(db, |c| db::delete_server(c, s.id)))
                .err()
        })
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}
