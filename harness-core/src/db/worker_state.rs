//! A worker's branch, tree, agent name and waits.

use super::*;

/// The sessions of the queue workers Harness started on `branch`, archived items' included: each item's current one and
/// those that ended (`save_usage`).
pub fn branch_sessions(conn: &Connection, branch: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT worker_session_id FROM queue_items WHERE branch = ?1 AND worker_session_id IS NOT NULL
             UNION SELECT u.session FROM queue_usage u JOIN queue_items i ON i.id = u.item_id WHERE i.branch = ?1 AND u.role = 'worker'",
        )
        .map_err(err)?;
    let sessions = stmt
        .query_map([branch], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err);
    sessions
}

/// Sets the working tree item `id` holds: a slot it took, or None once it gave the slot back.
pub fn set_worktree(conn: &Connection, id: i64, worktree: Option<&str>) -> Result<(), String> {
    // A working tree taken ends the wait for one.
    let sql = "UPDATE queue_items SET worktree = ?2, waiting = CASE WHEN ?2 IS NULL THEN waiting END, waiting_since = CASE WHEN ?2 IS NULL THEN waiting_since END WHERE id = ?1";
    conn.execute(sql, params![id, worktree])
        .map(|_| ())
        .map_err(err)
}

/// The name of task `id`'s agent: the one it has, else a new one no agent had before (names.rs `next_name`, from pair
/// `start`), recorded for the task.
pub fn name_agent(conn: &Connection, id: i64, start: usize) -> Result<String, String> {
    let had: Option<String> = conn
        .query_row(
            "SELECT agent_name FROM queue_items WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .map_err(err)?;
    if let Some(name) = had {
        return Ok(name);
    }
    let mut stmt = conn.prepare("SELECT name FROM agent_names").map_err(err)?;
    let used = stmt
        .query_map([], |r| r.get(0))
        .map_err(err)?
        .collect::<rusqlite::Result<_>>()
        .map_err(err)?;
    let name = crate::names::next_name(&used, start);
    conn.execute(
        "INSERT INTO agent_names (name, task_id) VALUES (?1, ?2)",
        params![name, id],
    )
    .map_err(err)?;
    conn.execute(
        "UPDATE queue_items SET agent_name = ?2 WHERE id = ?1",
        params![id, name],
    )
    .map_err(err)?;
    Ok(name)
}

/// Agent `name` now runs as Claude Code session `session_id`.
pub fn set_agent_session(conn: &Connection, name: &str, session_id: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE agent_names SET session_id = ?2 WHERE name = ?1",
        params![name, session_id],
    )
    .map(|_| ())
    .map_err(err)
}

/// Item `id`'s idle worker lost its working tree `tree` to a waiting item: it holds none until `worktree_cli` gives it
/// one again.
pub fn take_tree(conn: &Connection, id: i64, tree: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET worktree = NULL, taken_tree = ?2 WHERE id = ?1",
        params![id, tree],
    )
    .map(|_| ())
    .map_err(err)
}

/// Item `id`'s worker has a working tree again, so no tree of its was taken since.
pub fn forget_taken_tree(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET taken_tree = NULL WHERE id = ?1",
        [id],
    )
    .map(|_| ())
    .map_err(err)
}

/// Records why item `id` waits for a working tree, keeping when it started waiting; None ends the wait.
pub fn set_waiting(conn: &Connection, id: i64, reason: Option<&str>) -> Result<(), String> {
    let sql = "UPDATE queue_items SET waiting = ?2, waiting_since = CASE WHEN ?2 IS NULL THEN NULL ELSE COALESCE(waiting_since, CAST(strftime('%s', 'now') AS INTEGER)) END WHERE id = ?1";
    conn.execute(sql, params![id, reason])
        .map(|_| ())
        .map_err(err)
}

/// Item `id` stopped waiting for now but keeps its place in the line (`waiting_since`), so the panda goes until it waits again.
pub fn pause_waiting(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET waiting = NULL WHERE id = ?1",
        params![id],
    )
    .map(|_| ())
    .map_err(err)
}

/// Records the pull request's link and the head whose failed checks went to the worker.
pub fn saw_checks(conn: &Connection, id: i64, url: &str, head: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET pr_url = ?2, checks_head = ?3 WHERE id = ?1",
        params![id, url, head],
    )
    .map(|_| ())
    .map_err(err)
}

/// The checks failed and no worker is kept on the item (its pane is gone, or the item was in review): queued again in
/// the same place, for a new worker to fix `failure`.
pub fn requeue_checks(conn: &Connection, id: i64, head: &str, failure: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = 'queued', worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, checks_head = ?2, pr_failure = ?3, attempts = 0,
                updated_at = {NOW} WHERE id = ?1 AND state IN ('checks', 'review')"
        ),
        params![id, head, failure],
    )
    .map(|_| ())
    .map_err(err)
}
