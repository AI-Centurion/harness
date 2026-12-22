//! The GitHub or Jira issue each queue item was made from with an issue pane's Triage button, by its URL.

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

/// Links item `id` to the Jira issue at `url`.
pub fn set_jira_url(conn: &Connection, id: i64, url: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET jira_url = ?2 WHERE id = ?1",
        params![id, url],
    )
    .map(drop)
    .map_err(err)
}

/// The address of the Jira issue item `id` was made from; None for an item made any other way.
pub fn jira_url(conn: &Connection, id: i64) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT jira_url FROM queue_items WHERE id = ?1",
        [id],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
    .map(Option::flatten)
}

/// Keeps why the issue item `id` was made from could not be marked done.
pub fn set_issue_error(conn: &Connection, id: i64, error: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET issue_error = ?2 WHERE id = ?1",
        params![id, error],
    )
    .map(drop)
    .map_err(err)
}

/// The live item made from the Jira issue at `url`.
pub fn live_jira_item(conn: &Connection, url: &str) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT id FROM queue_items WHERE jira_url = ?1 AND archived_at IS NULL",
        [url],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// The Jira issues the sidebar leaves out: each with a live item, and each completed in the last 2 minutes without an
/// error, as Jira's search still finds an issue as not done for a while after it is.
pub fn taken_jira_urls(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT jira_url FROM queue_items WHERE jira_url IS NOT NULL AND (archived_at IS NULL
                OR (deleted = 0 AND issue_error IS NULL AND unixepoch(archived_at) > unixepoch('now') - 120))",
        )
        .map_err(err)?;
    let urls = stmt
        .query_map([], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>();
    urls.map_err(err)
}

/// A completed item whose issue could not be marked done, for the queue to show until the user dismisses it.
#[derive(Debug, PartialEq, Serialize)]
pub struct IssueError {
    pub id: i64,
    /// The address of the issue.
    pub url: String,
    pub error: String,
}

/// The `IssueError`s of `project`, newest first.
pub fn issue_errors(conn: &Connection, project: &str) -> Result<Vec<IssueError>, String> {
    let sql = "SELECT id, coalesce(jira_url, issue_url), issue_error FROM queue_items
         WHERE project_id = ?1 AND issue_error IS NOT NULL AND coalesce(jira_url, issue_url) IS NOT NULL ORDER BY archived_at DESC, id DESC";
    let mut stmt = conn.prepare(sql).map_err(err)?;
    let rows = stmt
        .query_map([project], |r| {
            Ok(IssueError {
                id: r.get(0)?,
                url: r.get(1)?,
                error: r.get(2)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub fn clear_issue_error(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET issue_error = NULL WHERE id = ?1",
        [id],
    )
    .map(drop)
    .map_err(err)
}
