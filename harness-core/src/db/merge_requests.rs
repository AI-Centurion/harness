//! The merges the user pressed that go on without them (`QueueItem::merge_requested`).

use super::*;

/// Records on the item that opened pull request `number` in `folder` (`item_for_pr`) that the user pressed merge and
/// it merges once its checks pass, as `how` (`queue::HARNESS_WAIT`, `queue::GITHUB_AUTO_MERGE` or `queue::GITHUB_AUTO_MERGE_HELD`).
pub fn set_merge_requested(conn: &Connection, folder: &str, number: i64, how: &str) -> Result<(), String> {
    let Some(id) = item_for_pr(conn, folder, number)? else { return Ok(()) };
    conn.execute("UPDATE queue_items SET merge_requested = ?2 WHERE id = ?1", params![id, how]).map(drop).map_err(err)
}

/// Clears the merge recorded as `how` on the item that opened pull request `number` in `folder`; one recorded the
/// other way stays.
pub fn clear_merge_requested(conn: &Connection, folder: &str, number: i64, how: &str) -> Result<(), String> {
    let Some(id) = item_for_pr(conn, folder, number)? else { return Ok(()) };
    conn.execute("UPDATE queue_items SET merge_requested = NULL WHERE id = ?1 AND merge_requested = ?2", params![id, how]).map(drop).map_err(err)
}

/// Clears every merge recorded as `how` whose pull request has not merged (no `pr_merged` event for it, nor a
/// merge the user did from Harness): run at start-up for `queue::HARNESS_WAIT`, as those waits ended with the app.
pub fn clear_unmerged_merge_requests(conn: &Connection, how: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET merge_requested = NULL WHERE merge_requested = ?1
            AND NOT EXISTS (SELECT 1 FROM queue_events e WHERE e.item_id = queue_items.id
                AND ((e.kind = 'pr_merged' AND e.detail = CAST(queue_items.pr_number AS TEXT)) OR (e.kind = 'action' AND e.detail = 'merge')))",
        [how],
    )
    .map(drop)
    .map_err(err)
}
