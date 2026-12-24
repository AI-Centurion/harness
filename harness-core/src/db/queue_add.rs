//! Reading the queue and adding items and conversations to it.

use super::*;

/// Whether the project bound to `?1` in the insert that uses it is in Production now (`production_key`): 1 or 0, for an
/// item's `production` column.
pub(super) const PRODUCTION_NOW: &str = "(SELECT COUNT(*) FROM settings WHERE key = 'project_production:' || ?1 AND value = '1')";

/// A project's queue in order, without its conversations (`talking`), which are not queue work.
pub fn queue_items(conn: &Connection, project: &str) -> Result<Vec<QueueItem>, String> {
    let sql = format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE project_id = ?1 AND state <> 'talking' AND archived_at IS NULL ORDER BY position");
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let items = stmt.query_map([project], to_queue_item).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    items
}

/// A project's live items in order, its conversations (`talking`) among them: every agent that may hold a branch.
pub fn items_with_conversations(conn: &Connection, project: &str) -> Result<Vec<QueueItem>, String> {
    let sql = format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE project_id = ?1 AND archived_at IS NULL ORDER BY position");
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let items = stmt.query_map([project], to_queue_item).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    items
}

pub fn queue_item(conn: &Connection, id: i64) -> Result<QueueItem, String> {
    conn.query_row(&format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE id = ?1 AND archived_at IS NULL"), [id], to_queue_item)
        .optional()
        .map_err(err)?
        .ok_or_else(|| "This item is no longer in the queue.".to_string())
}

/// Whether item `id` is archived; None when there has never been one with that number.
pub fn item_is_archived(conn: &Connection, id: i64) -> Result<Option<bool>, String> {
    conn.query_row("SELECT archived_at IS NOT NULL FROM queue_items WHERE id = ?1", [id], |r| r.get(0)).optional().map_err(err)
}

/// An archived item, as the archive opens it.
pub fn archived_item(conn: &Connection, id: i64) -> Result<QueueItem, String> {
    conn.query_row(&format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE id = ?1 AND archived_at IS NOT NULL"), [id], to_queue_item)
        .optional()
        .map_err(err)?
        .ok_or_else(|| "That item is not in the archive.".to_string())
}

/// Adds an item at the bottom of the project's queue, triaging under `triager_session_id`.
pub fn add_queue_item(conn: &Connection, project: &str, text: &str, images: &[String], triager_session_id: &str, agent_written: bool) -> Result<QueueItem, String> {
    let images = serde_json::to_string(images).map_err(|e| e.to_string())?;
    let sql = format!(
        "INSERT INTO queue_items (project_id, position, state, text, images, triager_session_id, agent_written, production, created_at, updated_at)
         VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'triaging', ?2, ?3, ?4, ?5, {PRODUCTION_NOW}, {NOW}, {NOW})
         RETURNING {QUEUE_COLUMNS}"
    );
    conn.query_row(&sql, params![project, text, images, triager_session_id, agent_written], to_queue_item).map_err(err)
}

/// Adds an item a conversation proposed, at the bottom of the project's queue: state `proposed`, which nothing starts
/// until the user confirms it (`confirm_queue_item`). Returns its number.
pub fn add_proposed_queue_item(conn: &Connection, project: &str, text: &str) -> Result<i64, String> {
    conn.query_row(
        &format!(
            "INSERT INTO queue_items (project_id, position, state, text, images, agent_written, production, created_at, updated_at)
             VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'proposed', ?2, '[]', 1, {PRODUCTION_NOW}, {NOW}, {NOW})
             RETURNING id"
        ),
        params![project, text],
        |r| r.get(0),
    )
    .map_err(err)
}

/// The conversation running in tmux pane `pane`, if one does: its project, the model Harness started it on, and its
/// first line.
pub fn talking_conversation(conn: &Connection, pane: &str) -> Result<Option<(String, Option<String>, String)>, String> {
    conn.query_row("SELECT project_id, model, text FROM queue_items WHERE state = 'talking' AND worker_pane = ?1 AND archived_at IS NULL", [pane], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?.lines().next().unwrap_or("").chars().take(120).collect()))
    })
    .optional()
    .map_err(err)
}

/// The conversation or queue worker running in tmux pane `pane`, if one does: its project, the model Harness started
/// it on, and its first line. For `harness queue cleanup` only; `harness queue add` stays with `talking_conversation`.
pub fn cleanup_caller(conn: &Connection, pane: &str) -> Result<Option<(String, Option<String>, String)>, String> {
    conn.query_row("SELECT project_id, model, text FROM queue_items WHERE state IN ('talking', 'working') AND worker_pane = ?1 AND archived_at IS NULL", [pane], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?.lines().next().unwrap_or("").chars().take(120).collect()))
    })
    .optional()
    .map_err(err)
}

/// Adds a cleanup item a conversation or a queue worker queued without the user, at the bottom of the project's queue: a chore, Triaging
/// with no triager yet, which the app's queue loop starts (queue.rs `step`). Returns its number.
pub fn add_cleanup_item(conn: &Connection, project: &str, text: &str, added_by: &str) -> Result<i64, String> {
    conn.query_row(
        &format!(
            "INSERT INTO queue_items (project_id, position, state, text, images, category, added_by, agent_written, production, created_at, updated_at)
             VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'triaging', ?2, '[]', 'chore', ?3, 1, {PRODUCTION_NOW}, {NOW}, {NOW})
             RETURNING id"
        ),
        params![project, text, added_by],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Adds an item Harness wrote itself (overnight.rs) at the bottom of the project's queue, with its "add" event: Triaging
/// with no triager yet, which the queue loop starts (queue.rs `step`). Its pull request never merges by itself, and
/// `model`, when given, outlasts triage. Returns its number.
pub fn add_harness_item(conn: &Connection, project: &str, text: &str, model: Option<&str>) -> Result<i64, String> {
    let id = conn
        .query_row(
            &format!(
                "INSERT INTO queue_items (project_id, position, state, text, images, agent_written, no_automerge, fixed_model, production, created_at, updated_at)
                 VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'triaging', ?2, '[]', 1, 1, ?3, {PRODUCTION_NOW}, {NOW}, {NOW})
                 RETURNING id"
            ),
            params![project, text, model],
            |r| r.get(0),
        )
        .map_err(err)?;
    add_event(conn, id, "action", Some("add"))?;
    Ok(id)
}

/// Whether the first item that opened pull request `number` in `folder` (`item_for_pr`) must not merge by itself.
pub fn pr_waits_for_user(conn: &Connection, folder: &str, number: i64) -> Result<bool, String> {
    conn.query_row(
        "SELECT COALESCE((SELECT no_automerge FROM queue_items WHERE pr_folder = ?1 AND pr_number = ?2 ORDER BY id LIMIT 1), 0)",
        params![folder, number],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Whether pull request `number` in `folder` stays open until the user merges it: the first item that opened it, archived
/// or not, must not merge by itself, or has automerge off after triage asked about it, which items that follow fixed steps
/// (any `kind` but `change`) never are.
pub fn merge_left_to_user(conn: &Connection, folder: &str, number: i64) -> Result<bool, String> {
    conn.query_row(
        "SELECT COALESCE((SELECT no_automerge OR (NOT automerge AND COALESCE(kind, 'change') = 'change')
            FROM queue_items WHERE pr_folder = ?1 AND pr_number = ?2 ORDER BY id LIMIT 1), 0)",
        params![folder, number],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Items in Triaging with no triager: cleanup items a conversation added while the app could not start one.
pub fn untriaged(conn: &Connection) -> Result<Vec<i64>, String> {
    let mut stmt = conn.prepare("SELECT id FROM queue_items WHERE state = 'triaging' AND triager_session_id IS NULL AND archived_at IS NULL ORDER BY id").map_err(err)?;
    let ids = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    ids
}

/// Moves a proposed item to Triaging under `triager_session_id`; refused for an item in any other state.
pub fn confirm_proposed(conn: &Connection, id: i64, triager_session_id: &str) -> Result<(), String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET state = 'triaging', triager_session_id = ?2, error = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'proposed'"),
            params![id, triager_session_id],
        )
        .map_err(err)?;
    if n == 0 {
        return Err("This item is no longer waiting to be added.".into());
    }
    Ok(())
}

/// Adds a conversation: a row of kind `conversation`, in state `talking`, outside the queue and its limit.
pub fn add_conversation(conn: &Connection, project: &str, text: &str, images: &[String], persona: &str) -> Result<QueueItem, String> {
    let images = serde_json::to_string(images).map_err(|e| e.to_string())?;
    let sql = format!(
        "INSERT INTO queue_items (project_id, position, state, kind, text, images, persona, created_at, updated_at)
         VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?1), 'talking', 'conversation', ?2, ?3, ?4, {NOW}, {NOW})
         RETURNING {QUEUE_COLUMNS}"
    );
    conn.query_row(&sql, params![project, text, images, persona], to_queue_item).map_err(err)
}

/// Records the pane and session a conversation runs in; false when the conversation has ended meanwhile.
pub fn set_talking(conn: &Connection, id: i64, pane: &str, session_id: &str, model: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET worker_pane = ?2, worker_session_id = ?3, model = ?4, agent_kind = CASE WHEN ?2 LIKE 'json:%' THEN 'json' ELSE 'terminal' END,
                    agent_folder = CASE WHEN ?2 LIKE 'json:%' THEN substr(?2, 6) END, updated_at = {NOW} WHERE id = ?1 AND state = 'talking' AND archived_at IS NULL"),
            params![id, pane, session_id, model],
        )
        .map_err(err)?;
    Ok(n > 0)
}
