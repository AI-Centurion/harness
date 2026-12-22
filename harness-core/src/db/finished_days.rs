//! Finished items by day, for the tickets chart of the global metrics.

use super::*;

/// How many items were finished on each UTC day that had any, oldest first, in project `project` or in all of them:
/// archived, not discarded, not conversations, as the `finished` figure of `project_metrics` counts them.
pub fn finished_per_day(
    conn: &Connection,
    project: Option<&str>,
) -> Result<Vec<(String, i64)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT date(archived_at), COUNT(*) FROM queue_items
             WHERE archived_at IS NOT NULL AND deleted = 0 AND kind IS NOT 'conversation' AND (?1 IS NULL OR project_id = ?1)
             GROUP BY 1 ORDER BY 1",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([project], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
