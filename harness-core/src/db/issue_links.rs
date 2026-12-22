//! The GitHub issue each queue item was made from with the issue pane's Triage button, by its URL.

use super::*;

/// Links item `id` to the GitHub issue at `url`.
pub fn set_issue_url(conn: &Connection, id: i64, url: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET issue_url = ?2 WHERE id = ?1",
        params![id, url],
    )
    .map_err(err)?;
    Ok(())
}

/// The URL of the GitHub issue item `id` was made from; None for an item made any other way.
pub fn issue_url(conn: &Connection, id: i64) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT issue_url FROM queue_items WHERE id = ?1",
        [id],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
    .map(Option::flatten)
}
