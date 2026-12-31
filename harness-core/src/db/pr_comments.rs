//! The comments on an item's pull request that were given to its worker (src-tauri queue/pr_comments.rs).

use super::*;

/// The GitHub ids of the comments given to item `id`'s worker so far.
pub fn handed_over_comments(conn: &Connection, id: i64) -> Result<std::collections::HashSet<String>, String> {
    let mut stmt = conn.prepare("SELECT comment_id FROM pr_comments_handed_over WHERE item_id = ?1").map_err(err)?;
    let ids = stmt.query_map(params![id], |r| r.get(0)).map_err(err)?;
    ids.collect::<Result<_, _>>().map_err(err)
}

/// Records that the comments with GitHub ids `comment_ids` were given to item `id`'s worker.
pub fn hand_over_comments(conn: &Connection, id: i64, comment_ids: &[String]) -> Result<(), String> {
    let mut stmt = conn.prepare("INSERT OR IGNORE INTO pr_comments_handed_over (item_id, comment_id) VALUES (?1, ?2)").map_err(err)?;
    for comment_id in comment_ids {
        stmt.execute(params![id, comment_id]).map_err(err)?;
    }
    Ok(())
}
