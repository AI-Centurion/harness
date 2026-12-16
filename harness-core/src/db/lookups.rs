//! Finding items by pane, parent or pull request.

use super::*;

/// The live item or conversation running in tmux pane `pane`, if one does.
pub fn pane_item(conn: &Connection, pane: &str) -> Result<Option<i64>, String> {
    conn.query_row("SELECT id FROM queue_items WHERE worker_pane = ?1 AND archived_at IS NULL", [pane], |r| r.get(0)).optional().map_err(err)
}

/// Records what the user did to the live item in tmux pane `pane`, if one runs there.
pub fn pane_action(conn: &Connection, pane: &str, action: &str) -> Result<(), String> {
    pane_item(conn, pane)?.map_or(Ok(()), |id| add_event(conn, id, "action", Some(action)))
}

/// Marks item `id` as spawned by item `parent` (`kind`: proposed, cleanup, checks, conflict, change or merged): it
/// joins the parent's group, as a follow-up if the parent had opened its pull request, else as before it.
pub fn set_spawn(conn: &Connection, id: i64, parent: i64, kind: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET parent_id = p.id, group_id = p.group_id, spawn_kind = ?3,
            spawn_type = CASE WHEN p.pr_number IS NULL THEN 'before_pr' ELSE 'follow_up' END
         FROM (SELECT id, group_id, pr_number FROM queue_items WHERE id = ?2) AS p WHERE queue_items.id = ?1 AND ?1 <> ?2",
        params![id, parent, kind],
    )
    .map(|_| ())
    .map_err(err)
}

/// How many items each of the project's groups spawned, by spawn type: `(group_id, spawn_type, count)`.
pub fn spawn_counts(conn: &Connection, project: &str) -> Result<Vec<(i64, String, i64)>, String> {
    let mut stmt = conn
        .prepare("SELECT group_id, spawn_type, COUNT(*) FROM queue_items WHERE project_id = ?1 AND parent_id IS NOT NULL GROUP BY group_id, spawn_type")
        .map_err(err)?;
    let rows = stmt.query_map([project], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    rows
}

/// The first item that opened pull request `number` in `folder`, archived or not.
pub fn item_for_pr(conn: &Connection, folder: &str, number: i64) -> Result<Option<i64>, String> {
    conn.query_row("SELECT MIN(id) FROM queue_items WHERE pr_folder = ?1 AND pr_number = ?2", params![folder, number], |r| r.get(0)).map_err(err)
}

/// The working trees items other than `id` recorded for pull request `number` in `folder` or its branch `branch`,
/// archived ones too, newest first.
pub fn pr_worktrees(conn: &Connection, folder: &str, number: i64, branch: &str, id: i64) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT worktree FROM queue_items WHERE pr_folder = ?1 AND (pr_number = ?2 OR branch = ?3) AND id <> ?4 AND worktree IS NOT NULL ORDER BY id DESC")
        .map_err(err)?;
    let trees = stmt.query_map(params![folder, number, branch, id], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    trees
}

/// The `deklonk` item spawned by item `id` (queue.rs `add_finishing`), archived or not: a pull request gets one ever.
pub fn deklonk_of(conn: &Connection, id: i64) -> Result<Option<i64>, String> {
    conn.query_row("SELECT MIN(id) FROM queue_items WHERE kind = 'deklonk' AND parent_id = ?1", params![id], |r| r.get(0)).map_err(err)
}

/// Whether item `id` has recorded the checks run on head commit `head`.
pub fn has_checks_run(conn: &Connection, id: i64, head: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM queue_events WHERE item_id = ?1 AND kind = 'checks_run' AND json_extract(detail, '$.head') = ?2)",
        params![id, head],
        |r| r.get(0),
    )
    .map_err(err)
}
