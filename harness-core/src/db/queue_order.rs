//! The queue's order and an item's own choices.

use super::*;

/// Moves an item before `before` (an item of the same project), or to the bottom when None.
pub fn move_queue_item(conn: &Connection, id: i64, before: Option<i64>) -> Result<(), String> {
    let item = queue_item(conn, id)?;
    let mut ids: Vec<i64> = queue_items(conn, &item.project_id)?.into_iter().map(|i| i.id).filter(|&i| i != id).collect();
    let at = before.and_then(|b| ids.iter().position(|&i| i == b)).unwrap_or(ids.len());
    ids.insert(at, id);
    let tx = conn.unchecked_transaction().map_err(err)?;
    for (n, i) in ids.iter().enumerate() {
        tx.execute("UPDATE queue_items SET position = ?2 WHERE id = ?1", params![i, n as i64 + 1]).map_err(err)?;
    }
    tx.execute(&format!("UPDATE queue_items SET updated_at = {NOW} WHERE id = ?1"), params![id]).map_err(err)?;
    tx.commit().map_err(err)
}

/// Sets the item's `model`, `persona` or `size`; its place stays.
pub fn set_queue_choice(conn: &Connection, id: i64, field: &str, value: &str) -> Result<(), String> {
    let column = match field {
        "model" => "model",
        "persona" => "persona",
        "size" => "size",
        _ => return Err(format!("An item has no {field} to change.")),
    };
    conn.execute(&format!("UPDATE queue_items SET {column} = ?2, updated_at = {NOW} WHERE id = ?1"), params![id, value])
        .map(|_| ())
        .map_err(err)
}

pub fn set_queue_paused(conn: &Connection, id: i64, on: bool) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET paused = ?2, updated_at = {NOW} WHERE id = ?1"), params![id, on]).map(|_| ()).map_err(err)
}

/// Turns item `id`'s automerge on or off: on, Harness merges its pull request once the checks pass and its worker has
/// finished (src-tauri pr_events.rs `merges_itself`). Turning it on clears why its worker stopped it (`stop_automerge`).
pub fn set_automerge(conn: &Connection, id: i64, on: bool) -> Result<(), String> {
    let sql = format!("UPDATE queue_items SET automerge = ?2, automerge_stop_reason = CASE WHEN ?2 THEN NULL ELSE automerge_stop_reason END, updated_at = {NOW} WHERE id = ?1");
    conn.execute(&sql, params![id, on]).map(|_| ()).map_err(err)
}

/// Turns item `id`'s automerge off for its worker, with `reason`, the question it has for the user: Harness then
/// never merges its pull request by itself until the user turns automerge on again (`set_automerge`).
pub fn stop_automerge(conn: &Connection, id: i64, reason: &str) -> Result<(), String> {
    let sql = format!("UPDATE queue_items SET automerge = 0, automerge_stop_reason = ?2, updated_at = {NOW} WHERE id = ?1");
    conn.execute(&sql, params![id, reason]).map(|_| ()).map_err(err)
}

pub fn set_queue_overnight(conn: &Connection, id: i64, on: bool) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET overnight = ?2, updated_at = {NOW} WHERE id = ?1"), params![id, on]).map(|_| ()).map_err(err)
}

/// Every image a queue item holds, which attachments::clean must keep.
pub fn queue_images(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare("SELECT images FROM queue_items").map_err(err)?;
    let rows: Vec<String> = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    Ok(rows.iter().flat_map(|j| serde_json::from_str::<Vec<String>>(j).unwrap_or_default()).collect())
}
