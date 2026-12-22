//! What the app has read of each agent's log, and the requests it answered.

use super::*;

/// Agent `handle`'s outbox offset and the ids of its requests already answered.
pub fn agent_state(
    conn: &Connection,
    handle: &str,
) -> Result<(u64, std::collections::HashSet<String>), String> {
    let offset: i64 = conn
        .query_row(
            "SELECT offset FROM agent_outboxes WHERE handle = ?1",
            [handle],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .unwrap_or(0);
    let mut stmt = conn
        .prepare("SELECT request_id FROM agent_answered WHERE handle = ?1")
        .map_err(err)?;
    let answered = stmt
        .query_map([handle], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    Ok((offset as u64, answered))
}

pub fn set_agent_offset(conn: &Connection, handle: &str, offset: u64) -> Result<(), String> {
    conn.execute(
        "INSERT INTO agent_outboxes (handle, offset) VALUES (?1, ?2) ON CONFLICT (handle) DO UPDATE SET offset = ?2",
        params![handle, offset as i64],
    )
    .map(drop)
    .map_err(err)
}

pub fn agent_answered(conn: &Connection, handle: &str, request_id: &str) -> Result<(), String> {
    conn.execute(
        "INSERT OR IGNORE INTO agent_answered (handle, request_id) VALUES (?1, ?2)",
        params![handle, request_id],
    )
    .map(drop)
    .map_err(err)
}

/// Starts agent `handle`'s record afresh at outbox offset `offset`, with nothing answered.
pub fn reset_agent(conn: &Connection, handle: &str, offset: u64) -> Result<(), String> {
    conn.execute("DELETE FROM agent_answered WHERE handle = ?1", [handle])
        .map_err(err)?;
    set_agent_offset(conn, handle, offset)
}

/// Deletes saved rules written for the Orchestrator older versions started, so `tmux::DEFAULT_RULES` applies.
// Kept: the releases before v0.95.0 are still downloadable, and one can update straight to the newest.
pub fn forget_orchestrator_rules(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "DELETE FROM settings WHERE key = 'rules' AND instr(value, 'You are the Orchestrator') > 0",
        [],
    )
    .map(drop)
    .map_err(err)
}
