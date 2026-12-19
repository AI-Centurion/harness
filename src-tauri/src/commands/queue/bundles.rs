//! Nesting a Todo or Overnight ticket under another, so one worker does them on stacked pull requests, and back.

use super::*;

/// Nests ticket `id` under ticket `lead` (`db::nest_item`, which says why when it refuses).
#[tauri::command(async)]
pub(crate) fn nest_item(db: State<Db>, id: i64, lead: i64) -> Result<(), String> {
    with_db(&db, |c| db::nest_item(c, id, lead))?;
    queue::nudge();
    Ok(())
}

/// Takes ticket `id` out of its bundle; it keeps its place in the queue.
#[tauri::command(async)]
pub(crate) fn unnest_item(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::unnest_item(c, id))?;
    queue::nudge();
    Ok(())
}
