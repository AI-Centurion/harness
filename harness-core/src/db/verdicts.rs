//! Saved merge verdicts and pull request views.

use super::*;

/// Whether pull request `number`, read in `folder`, may merge without the user at head commit `head`, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub folder: String,
    pub number: i64,
    pub head: String,
    pub yes: bool,
    pub reason: String,
    /// Seconds since the verdict.
    pub age: i64,
}

pub fn verdicts(conn: &Connection) -> Result<Vec<Verdict>, String> {
    let mut stmt = conn
        .prepare("SELECT folder, number, head, yes, reason, CAST(strftime('%s', 'now') AS INTEGER) - judged_at FROM pr_verdicts")
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Verdict {
                folder: r.get(0)?,
                number: r.get(1)?,
                head: r.get(2)?,
                yes: r.get(3)?,
                reason: r.get(4)?,
                age: r.get(5)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Saves a verdict, replacing the pull request's last one.
pub fn save_verdict(
    conn: &Connection,
    folder: &str,
    number: i64,
    head: &str,
    yes: bool,
    reason: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO pr_verdicts (folder, number, head, yes, reason, judged_at) VALUES (?1, ?2, ?3, ?4, ?5, CAST(strftime('%s', 'now') AS INTEGER))",
        params![folder, number, head, yes, reason],
    )
    .map(drop)
    .map_err(err)
}

pub fn delete_verdict(conn: &Connection, folder: &str, number: i64) -> Result<(), String> {
    conn.execute(
        "DELETE FROM pr_verdicts WHERE folder = ?1 AND number = ?2",
        params![folder, number],
    )
    .map(drop)
    .map_err(err)
}

/// Saves a pull request view, replacing the last one saved for it.
pub fn save_pr_view(
    conn: &Connection,
    folder: &str,
    number: i64,
    data: &str,
) -> Result<(), String> {
    conn.execute(
        &format!("INSERT OR REPLACE INTO pr_views (folder, number, data, fetched_at) VALUES (?1, ?2, ?3, {NOW})"),
        params![folder, number, data],
    )
    .map(drop)
    .map_err(err)
}

pub fn pr_view(conn: &Connection, folder: &str, number: i64) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT data FROM pr_views WHERE folder = ?1 AND number = ?2",
        params![folder, number],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

pub fn delete_pr_view(conn: &Connection, folder: &str, number: i64) -> Result<(), String> {
    conn.execute(
        "DELETE FROM pr_views WHERE folder = ?1 AND number = ?2",
        params![folder, number],
    )
    .map(drop)
    .map_err(err)
}
