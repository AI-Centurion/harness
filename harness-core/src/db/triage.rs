//! Moving a queue item through triage.

use super::*;

/// Sets the state and clears the error; `queued` from `hold` only, so a Cancel never undoes a triager's run.
pub fn set_queue_state(conn: &Connection, id: i64, state: &str) -> Result<(), String> {
    let from = if state == "queued" { "hold" } else { "queued" };
    conn.execute(&format!("UPDATE queue_items SET state = ?2, error = NULL, updated_at = {NOW} WHERE id = ?1 AND state = ?3"), params![id, state, from])
        .map(|_| ())
        .map_err(err)
}

/// Moves a queued or held item to the bottom of `project`'s queue and back to triage under session
/// `triager_session_id` (None: the queue loop starts one, `untriaged`), as its brief was written for the old project;
/// refused once a worker has taken it. A held item is no longer held: once triaged it is queued.
pub fn move_queue_item_to_project(conn: &Connection, id: i64, project: &str, triager_session_id: Option<&str>) -> Result<(), String> {
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET project_id = ?2, position = (SELECT COALESCE(MAX(position), 0) + 1 FROM queue_items WHERE project_id = ?2),
                    state = 'triaging', triager_session_id = ?3, hold_after_triage = 0, lead_id = NULL, error = NULL, updated_at = {NOW}
                 WHERE id = ?1 AND state IN ('queued', 'hold')"
            ),
            params![id, project, triager_session_id],
        )
        .map_err(err)?;
    if n == 0 {
        return Err("This item can no longer be moved.".into());
    }
    unnest_bundle(conn, id)
}

/// Starts a triager run on the item: Triaging under `triager_session_id`, with the change asked for (None for a first brief,
/// or to keep the note of a run being retried).
pub fn start_triage(conn: &Connection, id: i64, triager_session_id: &str, note: Option<&str>) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'triaging', triager_session_id = ?2, note = COALESCE(?3, note), lead_id = NULL, error = NULL, updated_at = {NOW} WHERE id = ?1"),
        params![id, triager_session_id, note],
    )
    .map(|_| ())
    .map_err(err)
}

/// Replaces a `clarify` item's text with `text`, which answers its questions, and sends it back to triage under
/// session `triager_session_id`. False when the item is no longer waiting in `clarify`.
pub fn answer_clarify(conn: &Connection, id: i64, text: &str, triager_session_id: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET text = ?2, clarify = NULL, state = 'triaging', triager_session_id = ?3, error = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'clarify'"),
            params![id, text, triager_session_id],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Replaces the text of an item no worker has taken (proposed, queued, hold or clarify) with `text`. A proposed item has
/// no brief yet and keeps its state; any other goes back to triage under session `triager_session_id`, as its brief came
/// from the old text, and a held one goes back on hold once its new brief is written (`finish_triage`). False when a
/// worker has taken the item since it was read.
pub fn edit_queue_text(conn: &Connection, id: i64, text: &str, triager_session_id: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET text = ?2,
                    hold_after_triage = CASE WHEN state = 'hold' THEN 1 ELSE hold_after_triage END,
                    triager_session_id = CASE WHEN state = 'proposed' THEN triager_session_id ELSE ?3 END,
                    state = CASE WHEN state = 'proposed' THEN 'proposed' ELSE 'triaging' END,
                    clarify = NULL, lead_id = NULL, error = NULL, updated_at = {NOW}
                 WHERE id = ?1 AND state IN ('proposed', 'queued', 'hold', 'clarify')"
            ),
            params![id, text, triager_session_id],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Replaces the text of a live item no worker has ever started on (`worker_started`), leaving its state and
/// brief alone. False when a worker has.
pub fn set_text_before_start(conn: &Connection, id: i64, text: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET text = ?2, updated_at = {NOW} WHERE id = ?1 AND archived_at IS NULL AND state <> 'talking'
                    AND NOT EXISTS (SELECT 1 FROM queue_events WHERE item_id = ?1 AND kind = 'working')"
            ),
            params![id, text],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Replaces item `id`'s text with `text` whatever its state, leaving its state and brief alone.
pub fn set_queue_text(conn: &Connection, id: i64, text: &str) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET text = ?2, updated_at = {NOW} WHERE id = ?1"), params![id, text]).map(|_| ()).map_err(err)
}

/// Marks the brief of an item no worker has taken (queued, hold, triaging, failed, work_failed or stopped) as edited
/// by the user, and sends the item back to triage under session `triager_session_id`, so its triager keeps their
/// text; a held one goes back on hold once triaged (`finish_triage`). The caller saves the text in the brief file.
/// False when the item is in no such state.
pub fn edit_queue_brief(conn: &Connection, id: i64, triager_session_id: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!(
                "UPDATE queue_items SET brief_edited = 1,
                    hold_after_triage = CASE WHEN state = 'hold' THEN 1 ELSE hold_after_triage END,
                    state = 'triaging', triager_session_id = ?2, lead_id = NULL, error = NULL, updated_at = {NOW}
                 WHERE id = ?1 AND state IN ('queued', 'hold', 'triaging', 'failed', 'work_failed', 'stopped')"
            ),
            params![id, triager_session_id],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// The brief a triager wrote, saved unless a later run (Retry or Request changes) has taken the item since.
/// A brief rewritten at the user's request goes to the bottom of the queue; one rewritten from a worker's report
/// keeps its place. Either way the worker's attempts start again from 0.
pub struct Brief<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub persona: &'a str,
    pub model: &'a str,
    pub model_reason: &'a str,
    pub size: &'a str,
    pub category: &'a str,
    /// Safe to merge without a person reading it once deklonked and green, and why (`QueueItem::automerge`).
    pub automerge: bool,
    pub automerge_reason: &'a str,
    /// Why the item cannot run on GitHub (`QueueItem::github_blocker`); empty when it can.
    pub github_blocker: &'a str,
    /// Questions about an unclear item: when any, the item goes to `clarify` instead of `queued`.
    pub clarify: &'a [crate::sessions::Ask],
}

pub fn finish_triage(conn: &Connection, id: i64, triager_session_id: &str, b: &Brief) -> Result<bool, String> {
    let sql = format!(
        "UPDATE queue_items SET state = CASE WHEN ?10 IS NOT NULL THEN 'clarify' WHEN hold_after_triage THEN 'hold' ELSE 'queued' END,
            hold_after_triage = CASE WHEN ?10 IS NULL THEN 0 ELSE hold_after_triage END, clarify = ?10, name = NULLIF(?9, ''),
            description = ?3, persona = ?4, model = COALESCE(fixed_model, ?5),
            model_reason = CASE WHEN fixed_model IS NULL THEN ?6 ELSE 'Chosen when Harness added it.' END, size = ?7,
            category = CASE WHEN added_by IS NULL THEN NULLIF(?8, '') ELSE 'chore' END, error = NULL, updated_at = {NOW},
            position = CASE WHEN note IS NULL THEN position
                ELSE (SELECT MAX(position) + 1 FROM queue_items q WHERE q.project_id = queue_items.project_id) END,
            automerge = ?11, automerge_reason = NULLIF(?12, ''), github_blocker = NULLIF(?13, ''), brief_edited = 0, note = NULL, worker_report = NULL, attempts = 0
         WHERE id = ?1 AND triager_session_id = ?2 AND state = 'triaging'"
    );
    let clarify = (!b.clarify.is_empty()).then(|| serde_json::to_string(b.clarify).unwrap_or_default());
    let n = conn
        .execute(&sql, params![id, triager_session_id, b.description, b.persona, b.model, b.model_reason, b.size, b.category, b.name, clarify, b.automerge, b.automerge_reason, b.github_blocker])
        .map_err(err)?;
    Ok(n > 0)
}

/// Puts item `id` on hold if it is still Triaging under `triager_session_id`, so its triager can move it to another
/// project (queue.rs `record_triage_move`); false when another run has taken it, or it is gone.
pub fn hold_triaging(conn: &Connection, id: i64, triager_session_id: &str) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET state = 'hold', updated_at = {NOW} WHERE id = ?1 AND triager_session_id = ?2 AND state = 'triaging'"),
            params![id, triager_session_id],
        )
        .map_err(err)?;
    Ok(n > 0)
}

pub fn fail_triage(conn: &Connection, id: i64, triager_session_id: &str, error: &str) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'failed', error = ?3, updated_at = {NOW} WHERE id = ?1 AND triager_session_id = ?2 AND state = 'triaging'"),
        params![id, triager_session_id, error],
    )
    .map(|_| ())
    .map_err(err)
}

/// The items whose triager failed, oldest first.
pub fn failed_triages(conn: &Connection) -> Result<Vec<i64>, String> {
    let mut stmt = conn.prepare("SELECT id FROM queue_items WHERE state = 'failed' AND archived_at IS NULL ORDER BY id").map_err(err)?;
    let ids = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    ids
}

/// At app start: a triager does not outlive the app, so a row still triaging has lost it.
pub fn fail_all_triage(conn: &Connection) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'failed', error = 'Harness quit before the ticket was written.', updated_at = {NOW} WHERE state = 'triaging' AND archived_at IS NULL"),
        [],
    )
    .map(|_| ())
    .map_err(err)
}
