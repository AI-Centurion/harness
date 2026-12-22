//! Each GitHub and Jira issue as last fetched, by its address, for its pane to show while it fetches the issue again.

use super::*;

/// Saves the issue at `url`, replacing the last one saved for it.
pub fn save_issue_view(conn: &Connection, url: &str, data: &str) -> Result<(), String> {
    let sql = format!(
        "INSERT OR REPLACE INTO issue_views (url, data, fetched_at) VALUES (?1, ?2, {NOW})"
    );
    conn.execute(&sql, params![url, data])
        .map(drop)
        .map_err(err)
}

/// Saves the issue at `url` as a list gives it, without its comments, unless one is saved already.
pub fn save_listed_issue(conn: &Connection, url: &str, data: &str) -> Result<(), String> {
    let sql =
        format!("INSERT OR IGNORE INTO issue_views (url, data, fetched_at) VALUES (?1, ?2, {NOW})");
    conn.execute(&sql, params![url, data])
        .map(drop)
        .map_err(err)
}

pub fn issue_view(conn: &Connection, url: &str) -> Result<Option<String>, String> {
    conn.query_row("SELECT data FROM issue_views WHERE url = ?1", [url], |r| {
        r.get(0)
    })
    .optional()
    .map_err(err)
}

/// Drops the saved issues on `site`, as when it is disconnected.
pub fn delete_issue_views(conn: &Connection, site: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM issue_views WHERE substr(url, 1, length(?1) + 1) = ?1 || '/'",
        [site],
    )
    .map(drop)
    .map_err(err)
}
