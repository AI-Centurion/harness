//! Starting, failing, retrying and reporting a worker's work.

use super::*;

/// Every queue item of every project, in queue order; the scheduler (queue.rs) groups them by project.
pub fn all_queue_items(conn: &Connection) -> Result<Vec<QueueItem>, String> {
    let mut stmt = conn.prepare(&format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE archived_at IS NULL ORDER BY position")).map_err(err)?;
    let items = stmt.query_map([], to_queue_item).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    items
}

/// Hands a queued item to the worker just started in `pane`, numbered with the lowest number no other live pane holds;
/// false when the item is no longer queued.
pub fn start_work(conn: &Connection, id: i64, pane: &str, session_id: &str, branch: &str, worktree: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET state = 'working', worker_pane = ?2, worker_session_id = ?3, branch = ?4, worktree = NULLIF(?5, ''),
                    agent_number = (WITH RECURSIVE n(v) AS (SELECT 1 UNION ALL SELECT v + 1 FROM n WHERE v <= (SELECT COUNT(*) FROM queue_items WHERE agent_number IS NOT NULL))
                        SELECT MIN(v) FROM n WHERE v NOT IN (SELECT agent_number FROM queue_items WHERE worker_pane IS NOT NULL
                            AND archived_at IS NULL AND agent_number IS NOT NULL AND id != ?1)),
                    agent_kind = CASE WHEN ?2 LIKE 'json:%' THEN 'json' ELSE 'terminal' END,
                    agent_folder = CASE WHEN ?2 LIKE 'json:%' THEN substr(?2, 6) END,
                    error = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'queued'"
            ),
            params![id, pane, session_id, branch, worktree],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Records the pane a running worker or conversation moved to, and how it runs now (`json` or `terminal`); its JSON
/// agent's folder stays. False when it no longer runs.
pub fn set_agent_pane(conn: &Connection, id: i64, pane: &str, kind: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET worker_pane = ?2, agent_kind = ?3, updated_at = {NOW} WHERE id = ?1 AND worker_pane IS NOT NULL AND archived_at IS NULL"),
            params![id, pane, kind],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// How many worker starts that fail or die without a report an item gets before it goes to `work_failed`.
pub const WORK_ATTEMPTS: i64 = 2;

/// The user ended item `id`'s worker, in `working` or `checks`: records it, closes the worker (`stop_work`,
/// `close_checks_worker`), and makes the item's servers the agent's own, so they all stop now it is gone.
pub fn end_worker(conn: &Connection, id: i64) -> Result<(), String> {
    add_event(conn, id, "action", Some("stop"))?;
    stop_work(conn, id)?;
    // Without its pane recorded, a JSON agent is not started again (queue.rs `restart_agents`).
    close_checks_worker(conn, id)?;
    make_servers_agents_own(conn, id)
}

/// The user ended a working item's worker: `stopped`, in the same place. The worker's session id stays, so its page
/// still opens.
pub fn stop_work(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET state = 'stopped', worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'working'"), [id])
        .map(|_| ())
        .map_err(err)
}

/// A worker failed: its start (`from` is `queued`) or it died without a report (`from` is `working`). The item
/// stays queued, to start again in the same place, until its last attempt, when it goes to `work_failed` with `error`.
pub fn fail_work(conn: &Connection, id: i64, from: &str, error: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET attempts = attempts + 1, worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW},
                state = CASE WHEN attempts + 1 >= {WORK_ATTEMPTS} THEN 'work_failed' ELSE 'queued' END,
                error = CASE WHEN attempts + 1 >= {WORK_ATTEMPTS} THEN ?3 ELSE NULL END
             WHERE id = ?1 AND state = ?2"
        ),
        params![id, from, error],
    )
    .map(|_| ())
    .map_err(err)
}

/// Retry or Start again on an item whose worker failed or was ended: queued again, in the same place, with its
/// attempts from 0.
pub fn retry_work(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'queued', attempts = 0, error = NULL, updated_at = {NOW} WHERE id = ?1 AND state IN ('work_failed', 'stopped')"),
        [id],
    )
    .map(|_| ())
    .map_err(err)
}

/// A worker reported that it stopped without finishing: the item goes to the triager under `triager_session_id`
/// with the report.
pub fn report_work(conn: &Connection, id: i64, triager_session_id: &str, report: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = 'triaging', worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, triager_session_id = ?2, worker_report = ?3, error = NULL,
                updated_at = {NOW} WHERE id = ?1 AND state = 'working'"
        ),
        params![id, triager_session_id, report],
    )
    .map(|_| ())
    .map_err(err)
}

/// A worker reported `brief wrong`: the item waits in `clarify`, with the report and no questions, for a conversation
/// with the user.
pub fn report_brief_wrong(conn: &Connection, id: i64, report: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = 'clarify', clarify = NULL, worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, worker_report = ?2, error = NULL,
                updated_at = {NOW} WHERE id = ?1 AND state = 'working'"
        ),
        params![id, report],
    )
    .map(|_| ())
    .map_err(err)
}

/// A worker reported `done` with pull request `number`, read in `folder`: the item waits on its checks with the worker
/// kept.
/// Keeps a worker's `done` report on the item, for the archive.
pub fn save_report(conn: &Connection, id: i64, report: &str) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET worker_report = ?2 WHERE id = ?1", params![id, report]).map(|_| ()).map_err(err)
}
