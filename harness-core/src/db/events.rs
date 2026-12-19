//! A queue item's events, notes and pending messages.

use super::*;

/// Records a touch point on item `id`; see the `queue_events` table.
pub fn add_event(
    conn: &Connection,
    id: i64,
    kind: &str,
    detail: Option<&str>,
) -> Result<(), String> {
    conn.execute(
        &format!("INSERT INTO queue_events VALUES (?1, {NOW}, ?2, ?3)"),
        params![id, kind, detail],
    )
    .map(|_| ())
    .map_err(err)
}

/// Sets item `id`'s title (the short description the queue shows) and records the old one in its history.
pub fn rename_queue_item(conn: &Connection, id: i64, name: &str) -> Result<(), String> {
    let item = queue_item(conn, id)?;
    let old = item
        .description
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| item.text.lines().next().unwrap_or_default().to_string());
    conn.execute(
        &format!("UPDATE queue_items SET description = ?2, updated_at = {NOW} WHERE id = ?1"),
        params![id, name],
    )
    .map_err(err)?;
    add_event(conn, id, "renamed", Some(&old))
}

/// A message waiting to be posted into item `item_id`'s agent: one `harness message` left for a conversation, or, with
/// `harness`, one Harness wrote itself (queue.rs `announce_commands`).
#[derive(Debug, PartialEq)]
pub struct PendingMessage {
    pub id: i64,
    pub item_id: i64,
    pub text: String,
    pub harness: bool,
}

/// Leaves `text` for item `item_id`'s agent, for the app to post into it, as Harness's own with `harness`; returns the
/// row's id.
pub fn add_pending_message(
    conn: &Connection,
    item_id: i64,
    text: &str,
    harness: bool,
) -> Result<i64, String> {
    conn.execute(
        &format!("INSERT INTO pending_messages (item_id, text, harness, created_at) VALUES (?1, ?2, ?3, {NOW})"),
        params![item_id, text, harness],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

/// Every message waiting to be posted, oldest first.
pub fn pending_messages(conn: &Connection) -> Result<Vec<PendingMessage>, String> {
    let mut stmt = conn
        .prepare("SELECT id, item_id, text, harness FROM pending_messages ORDER BY id")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(PendingMessage {
                id: r.get(0)?,
                item_id: r.get(1)?,
                text: r.get(2)?,
                harness: r.get(3)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Deletes pending message `id`, once it is posted or its conversation has ended.
pub fn remove_pending_message(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM pending_messages WHERE id = ?1", [id])
        .map(drop)
        .map_err(err)
}

/// Adds a note to item `id`'s history; `updated_at` moves so an open item reloads its history.
pub fn add_queue_note(conn: &Connection, id: i64, text: &str) -> Result<(), String> {
    add_event(conn, id, "note", Some(text))?;
    touch_queue_item(conn, id)
}

/// Moves item `id`'s `updated_at` to now, so an open item reloads what is kept outside the database, such as its brief.
pub fn touch_queue_item(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET updated_at = {NOW} WHERE id = ?1"),
        [id],
    )
    .map(|_| ())
    .map_err(err)
}

/// One entry in an item's history: a note, or a rename with the title it had before.
#[derive(Serialize)]
pub struct HistoryEntry {
    pub at: String,
    pub kind: String,
    pub text: String,
}

/// Item `id`'s notes and renames, oldest first.
pub fn queue_history(conn: &Connection, id: i64) -> Result<Vec<HistoryEntry>, String> {
    let mut stmt = conn
        .prepare("SELECT at, kind, COALESCE(detail, '') FROM queue_events WHERE item_id = ?1 AND kind IN ('note', 'renamed') ORDER BY at, rowid")
        .map_err(err)?;
    let rows = stmt
        .query_map([id], |r| {
            Ok(HistoryEntry {
                at: r.get(0)?,
                kind: r.get(1)?,
                text: r.get(2)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// The newest of item `id`'s events whose kind is one of `kinds`.
pub fn last_event(conn: &Connection, id: i64, kinds: &[&str]) -> Result<Option<String>, String> {
    let kinds = serde_json::to_string(kinds).map_err(|e| e.to_string())?;
    conn.query_row(
        "SELECT kind FROM queue_events WHERE item_id = ?1 AND kind IN (SELECT value FROM json_each(?2)) ORDER BY at DESC, rowid DESC LIMIT 1",
        params![id, kinds],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}
