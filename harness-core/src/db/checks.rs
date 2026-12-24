//! Waiting on and reviewing a pull request's checks.

use super::*;

/// The user ended the worker kept on item `id` while its checks run: the worker is gone, and the item waits on the checks.
pub fn close_checks_worker(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'checks'"), [id]).map(|_| ()).map_err(err)
}

/// The checks of item `id`'s open pull request passed: its worker is closed, and the item waits for the merge in `review`.
pub fn review_checks(conn: &Connection, id: i64) -> Result<(), String> {
    leave_checks(conn, id, "review")
}

/// Item `id`'s pull request `number` merged, and the item stays in `review` until the user archives it.
pub fn keep_merged_in_review(conn: &Connection, id: i64, number: i64) -> Result<(), String> {
    review_checks(conn, id)?;
    add_event(conn, id, "pr_merged", Some(&number.to_string()))
}

/// Item `id`'s pull request was closed without a merge: its worker is closed, and the item is `stopped` until the user
/// starts it again.
pub fn stop_checks(conn: &Connection, id: i64) -> Result<(), String> {
    leave_checks(conn, id, "stopped")
}

/// Item `id`, waiting on its checks or in review, goes to `state` with its worker closed.
pub(super) fn leave_checks(conn: &Connection, id: i64, state: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = ?2, worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW}
             WHERE id = ?1 AND state IN ('checks', 'review')"
        ),
        params![id, state],
    )
    .map(|_| ())
    .map_err(err)
}

/// The user moved item `id` out of `checks`: to `work_failed`, with an error saying so, or back to `queued` for a new
/// worker, its attempts counted from none. Its worker is closed. False when it was no longer waiting on its checks.
pub fn leave_checks_by_hand(conn: &Connection, id: i64, state: &str) -> Result<bool, String> {
    let error = match state {
        "work_failed" => Some("Marked failed while its checks ran."),
        "queued" => None,
        _ => return Err(format!("An item waiting on its checks cannot be set to {state}.")),
    };
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET state = ?2, error = ?3, attempts = 0, worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL,
                    updated_at = {NOW} WHERE id = ?1 AND state = 'checks'"
            ),
            params![id, state, error],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// A worker reported its brief done without a pull request: its pane is closed, and the item waits in review for the
/// user to look at it.
pub fn review_work(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'review', worker_pane = NULL, agent_number = NULL, agent_kind = NULL, agent_folder = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'working'"),
        [id],
    )
    .map(|_| ())
    .map_err(err)
}

/// The checks of item `id`'s pull request, in review, run again (a new push, or a run started again): it waits on them.
pub fn rerun_checks(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET state = 'checks', updated_at = {NOW} WHERE id = ?1 AND state = 'review'"), [id]).map(|_| ()).map_err(err)
}

/// Item `id`'s branch is now `branch`. The one before stays in its `earlier_branches` (a trigger in migrations.rs).
pub fn set_branch(conn: &Connection, id: i64, branch: &str) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET branch = ?2 WHERE id = ?1", params![id, branch]).map(|_| ()).map_err(err)
}

/// Item `id`'s pull request is in the repository at `folder`.
pub fn set_pr_folder(conn: &Connection, id: i64, folder: &str) -> Result<(), String> {
    conn.execute("UPDATE queue_items SET pr_folder = ?2 WHERE id = ?1", params![id, folder]).map(|_| ()).map_err(err)
}

pub fn await_checks(conn: &Connection, id: i64, number: i64, folder: &str) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET state = 'checks', pr_number = ?2, pr_folder = ?3, pr_failure = NULL, error = NULL,
                updated_at = {NOW} WHERE id = ?1 AND state = 'working'"
        ),
        params![id, number, folder],
    )
    .map(|_| ())
    .map_err(err)
}
