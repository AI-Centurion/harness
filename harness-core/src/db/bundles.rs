//! Bundles: tickets nested under a lead ticket (`lead_id`), which one worker does together on the lead's branch and in its
//! pull request. Only the lead takes a place in the queue; its nested tickets start, and wait for its pull request to
//! merge, with it.

use super::*;

/// The most tickets a bundle holds: its lead and four nested under it.
pub const BUNDLE_MAX: usize = 5;

/// The states of a ticket in Todo or Overnight that may be nested, or nested under: waiting for a worker, with a brief
/// or one on the way.
const NESTABLE: &[&str] = &["queued", "triaging", "hold"];

/// Why ticket `item` cannot be nested, or nested under, by its own fields; None when it can.
fn not_nestable(item: &QueueItem) -> Option<String> {
    if !NESTABLE.contains(&item.state.as_str()) {
        return Some(format!("T{} is not in Todo or Overnight.", item.id));
    }
    // An item Harness added for a pull request works on that pull request's branch.
    (item.kind.is_some() || item.pr_number.is_some()).then(|| format!("T{} works on a pull request of its own.", item.id))
}

/// Nests ticket `id` under ticket `lead`, both in the same project's Todo or Overnight. Refused when `lead` is itself
/// nested, `id` leads a bundle of its own, or the bundle holds `BUNDLE_MAX` tickets already.
pub fn nest_item(conn: &Connection, id: i64, lead: i64) -> Result<(), String> {
    if id == lead {
        return Err("A ticket cannot be nested under itself.".into());
    }
    let (item, lead_item) = (queue_item(conn, id)?, queue_item(conn, lead)?);
    if let Some(why) = not_nestable(&item).or_else(|| not_nestable(&lead_item)) {
        return Err(why);
    }
    if item.project_id != lead_item.project_id {
        return Err("Only tickets of the same project nest.".into());
    }
    if lead_item.lead_id.is_some() {
        return Err(format!("T{lead} is nested under another ticket."));
    }
    if !nested_items(conn, id)?.is_empty() {
        return Err(format!("T{id} leads a bundle of its own."));
    }
    let others = nested_items(conn, lead)?.iter().filter(|i| i.id != id).count();
    if others + 2 > BUNDLE_MAX {
        return Err(format!("A bundle holds at most {BUNDLE_MAX} tickets."));
    }
    set_lead(conn, id, Some(lead))
}

/// Takes ticket `id` out of its bundle; it keeps its place in the queue.
pub fn unnest_item(conn: &Connection, id: i64) -> Result<(), String> {
    set_lead(conn, id, None)
}

fn set_lead(conn: &Connection, id: i64, lead: Option<i64>) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET lead_id = ?2, updated_at = {NOW} WHERE id = ?1"), params![id, lead]).map(|_| ()).map_err(err)
}

/// The live tickets nested under `lead`, in queue order.
pub fn nested_items(conn: &Connection, lead: i64) -> Result<Vec<QueueItem>, String> {
    let sql = format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE lead_id = ?1 AND archived_at IS NULL ORDER BY position");
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let items = stmt.query_map([lead], to_queue_item).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    items
}

/// Ends the bundle `lead` leads: its live tickets are nested under nothing, and those it took to In progress without a
/// pane of their own go back to Todo. Archived tickets stay nested, so their pull request still names the lead as the
/// item that opened it (lookups.rs `SHARES_LEAD_PR`).
pub fn unnest_bundle(conn: &Connection, lead: i64) -> Result<(), String> {
    conn.execute(
        &format!(
            "UPDATE queue_items SET lead_id = NULL, updated_at = {NOW},
                state = CASE WHEN state = 'working' AND worker_pane IS NULL THEN 'queued' ELSE state END
             WHERE lead_id = ?1 AND archived_at IS NULL"
        ),
        [lead],
    )
    .map(|_| ())
    .map_err(err)
}

/// Hands queued nested ticket `id` to its lead's worker, which does it on the lead's branch; it has no pane and no
/// branch of its own. False when it is no longer queued and nested.
pub fn start_nested(conn: &Connection, id: i64) -> Result<bool, String> {
    let n = conn
        .execute(
            &format!("UPDATE queue_items SET state = 'working', error = NULL, updated_at = {NOW} WHERE id = ?1 AND state = 'queued' AND lead_id IS NOT NULL"),
            [id],
        )
        .map_err(err)?;
    Ok(n > 0)
}

/// Nested ticket `id`, which its lead's worker had, waits in Todo again under the same lead: the lead is queued to start
/// again.
pub fn requeue_nested(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE queue_items SET state = 'queued', updated_at = {NOW} WHERE id = ?1 AND state = 'working'"), [id])
        .map(|_| ())
        .map_err(err)
}

/// Nested ticket `id` was left out of its lead's pull request: it waits in Todo as a ticket of its own, out of the
/// bundle, with why in `error`, which the queue shows and its next worker is told.
pub fn return_nested(conn: &Connection, id: i64, error: &str) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE queue_items SET state = 'queued', error = ?2, lead_id = NULL, updated_at = {NOW} WHERE id = ?1 AND state IN ('queued', 'working')"),
        params![id, error],
    )
    .map(|_| ())
    .map_err(err)
}
