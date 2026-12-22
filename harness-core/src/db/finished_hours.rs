//! Today's finished items by local hour, for the hands-on time chart.

use super::*;

/// How many items were finished in each local hour of today, 0 to 23, across all projects: archived, not discarded,
/// not conversations, as the `finished` figure of `project_metrics` counts them. `archived_at` is stored in UTC.
pub fn finished_per_hour_today(conn: &Connection) -> Result<[i64; 24], String> {
    let mut stmt = conn
        .prepare(
            "SELECT CAST(strftime('%H', archived_at, 'localtime') AS INTEGER), count(*) FROM queue_items
             WHERE archived_at IS NOT NULL AND deleted = 0 AND kind IS NOT 'conversation'
               AND date(archived_at, 'localtime') = date('now', 'localtime')
             GROUP BY 1",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
        .map_err(err)?;
    let mut hours = [0; 24];
    for row in rows {
        let (hour, count) = row.map_err(err)?;
        hours[hour as usize] = count;
    }
    Ok(hours)
}
