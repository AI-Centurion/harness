//! The Code quality menu of a pull request: the steps pressed on it, the pull requests its items opened, and whether
//! its ticket was made in Production.

use super::*;

/// Records a press of step `step` (a kind in queue.rs `CODE_QUALITY`) of pull request `number` in `folder`.
pub fn add_quality_press(
    conn: &Connection,
    folder: &str,
    number: i64,
    step: &str,
) -> Result<(), String> {
    conn.execute(
        &format!("INSERT INTO code_quality_presses VALUES (?1, ?2, ?3, {NOW})"),
        params![folder, number, step],
    )
    .map(|_| ())
    .map_err(err)
}

/// The steps pressed on pull request `number` in `folder`, each with the time of its newest press.
pub fn quality_presses(
    conn: &Connection,
    folder: &str,
    number: i64,
) -> Result<Vec<(String, String)>, String> {
    let mut stmt = conn.prepare("SELECT step, MAX(pressed_at) FROM code_quality_presses WHERE folder = ?1 AND number = ?2 GROUP BY step").map_err(err)?;
    let rows = stmt
        .query_map(params![folder, number], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err);
    rows
}

/// The pull requests the code-quality items of pull request `number` in `folder` opened, archived items too: an item
/// keeps the pull request it works on in `merged_prs`, and takes its own pull request's number once it opens one.
pub fn quality_prs(conn: &Connection, folder: &str, number: i64) -> Result<Vec<i64>, String> {
    let kinds = crate::queue::CODE_QUALITY
        .iter()
        .map(|k| format!("'{k}'"))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT DISTINCT pr_number FROM queue_items WHERE pr_folder = ?1 AND kind IN ({kinds}) AND pr_number <> ?2
            AND EXISTS (SELECT 1 FROM json_each(merged_prs) WHERE json_extract(value, '$.number') = ?2) ORDER BY pr_number"
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let rows = stmt
        .query_map(params![folder, number], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err);
    rows
}

/// Whether the item that opened pull request `number` in `folder` was added in Production; false when no item opened
/// it or the item was added before Harness recorded it. Finishing items that work on the pull request are left out.
pub fn made_in_production(conn: &Connection, folder: &str, number: i64) -> Result<bool, String> {
    let finishing = ["checks", "conflict", "change"]
        .iter()
        .chain(crate::queue::CODE_QUALITY)
        .map(|k| format!("'{k}'"))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT COALESCE((SELECT production FROM queue_items WHERE pr_folder = ?1 AND pr_number = ?2
            AND (kind IS NULL OR kind NOT IN ({finishing})) ORDER BY id LIMIT 1), 0)"
    );
    conn.query_row(&sql, params![folder, number], |r| r.get(0))
        .map_err(err)
}
