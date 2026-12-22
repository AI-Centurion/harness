//! Items that finish merged pull requests.

use super::*;

/// A pull request a `conflict` item resolves the conflicts of (`note`: its base branch), or one an old `merged` item
/// cleaned up after; Harness no longer adds `merged` items, but old saved ones load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergedPr {
    pub number: i64,
    pub title: String,
    pub branch: String,
    pub note: String,
    /// The branch it merged into when that is another pull request's, not the default branch: the main checkout is not updated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into_branch: Option<String>,
    /// For a `conflict` item's pull request, the working tree its conflicts are resolved in, once its worker starts: the
    /// one the pull request's branch is checked out in (queue.rs `own_trees`); None when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
    /// For a `conflict` item's pull request, whether the item that opened it waits for the user to merge
    /// (`pr_waits_for_user`): its worker leaves it open once its checks pass.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waits_for_user: bool,
}

/// An item Harness adds for a pull request: failed checks, conflicts or a change asked for (queue.rs `add_finishing`).
pub struct NewFinishing<'a> {
    pub project: &'a str,
    pub position: i64,
    pub kind: &'a str,
    pub text: &'a str,
    /// What the item card lists under its title.
    pub description: &'a str,
    pub model: &'a str,
    pub branch: Option<&'a str>,
    pub worktree: Option<&'a str>,
    pub number: i64,
    pub folder: &'a str,
    /// Set for an item that goes through triage first, as its triager's session; None queues it as written.
    pub triager: Option<&'a str>,
    /// For a `conflict` or code-quality item, its pull request.
    pub merged: Option<&'a MergedPr>,
}

/// Inserts the item at `position`, moving the items there and below down one; returns its id.
pub fn add_finishing_item(conn: &Connection, n: &NewFinishing) -> Result<i64, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    // Found before the insert, which would match itself; a pull request no item opened starts its own group.
    let parent = item_for_pr(&tx, n.folder, n.number)?;
    tx.execute(
        "UPDATE queue_items SET position = position + 1 WHERE project_id = ?1 AND position >= ?2",
        params![n.project, n.position],
    )
    .map_err(err)?;
    let id = tx
        .query_row(
            &format!(
                "INSERT INTO queue_items (project_id, position, state, text, images, description, persona, model, size, overlaps,
                    branch, worktree, kind, pr_number, pr_folder, triager_session_id, merged_prs, agent_written, production, created_at, updated_at)
                 VALUES (?1, ?2, CASE WHEN ?10 IS NULL THEN 'queued' ELSE 'triaging' END, ?3, '[]', ?12, 'coder', ?4, 'small', '[]',
                    ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1, {PRODUCTION_NOW}, {NOW}, {NOW}) RETURNING id"
            ),
            params![
                n.project,
                n.position,
                n.text,
                n.model,
                n.branch,
                n.worktree,
                n.kind,
                n.number,
                n.folder,
                n.triager,
                n.merged.map(|m| serde_json::to_string(&[m]).unwrap_or_default()),
                n.description
            ],
            |r| r.get(0),
        )
        .map_err(err)?;
    if let Some(parent) = parent {
        set_spawn(&tx, id, parent, n.kind)?;
    }
    tx.commit().map_err(err)?;
    Ok(id)
}

/// Sets the text, description and pull requests of a `conflict` item that has not started; false when it has (or is gone),
/// so a worker that started in between keeps the item it was given.
pub fn update_merged_item(
    conn: &Connection,
    id: i64,
    text: &str,
    description: &str,
    prs: &[MergedPr],
) -> Result<bool, String> {
    let prs = serde_json::to_string(prs).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET text = ?2, description = ?3, merged_prs = ?4, updated_at = {NOW} WHERE id = ?1 AND state = 'queued' AND worker_pane IS NULL"),
            params![id, text, description, prs],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Conflict item `id`, whose worker is running, resolves pull requests `prs` too, under the new text `text` and
/// description `description`. A worker that reported done goes back to `working`, so the item waits for its next
/// report. False when the worker was closed in between.
pub fn update_started_merged_item(
    conn: &Connection,
    id: i64,
    text: &str,
    description: &str,
    prs: &[MergedPr],
) -> Result<bool, String> {
    let prs = serde_json::to_string(prs).map_err(|e| e.to_string())?;
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET text = ?2, description = ?3, merged_prs = ?4,
                    state = CASE WHEN state IN ('checks', 'review') THEN 'working' ELSE state END, updated_at = {NOW}
                 WHERE id = ?1 AND state IN ('working', 'checks', 'review', 'talking') AND worker_pane IS NOT NULL"
            ),
            params![id, text, description, prs],
        )
        .map_err(err)?;
    Ok(n > 0)
}
