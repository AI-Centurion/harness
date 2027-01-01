//! Comment threads: the Jira issues, GitHub issues and GitHub pull requests that involve the user, each with its
//! comments, shown in its own tab in Collaborate (src-tauri/src/comment_threads.rs). Only the owner reads them, as with
//! Slack threads (db/slack.rs): no guest sees them.

use super::*;

pub const GITHUB: &str = "github";
pub const JIRA: &str = "jira";

/// A thread as its tab shows it. `unread`: its comments from others created after `read_at`.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct CommentThread {
    pub id: i64,
    /// `jira` or `github`.
    pub source: String,
    /// The Jira project key, or the repository as `owner/name`.
    pub place: String,
    /// The Jira issue key, or the GitHub issue or pull request number.
    pub item: String,
    /// `issue` or `pull_request`.
    pub kind: String,
    pub title: String,
    pub url: String,
    /// The Harness project it was found through.
    pub project: String,
    pub unread: i64,
    pub read_at: Option<String>,
    pub last_comment_at: Option<String>,
}

/// One comment, with its time as UTC in `NOW`'s format (`comment_time`). `mine`: the user wrote it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct ThreadComment {
    pub id: String,
    pub author: String,
    pub mine: bool,
    pub body: String,
    pub url: String,
    pub created_at: String,
}

/// An item that involves the user, with every comment on it, as a poll finds it.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundItem {
    pub source: String,
    pub place: String,
    pub item: String,
    pub kind: String,
    pub title: String,
    pub url: String,
    pub comments: Vec<ThreadComment>,
}

/// `raw`, a time as GitHub (`2026-01-02T03:04:05Z`) or Jira (`2026-01-02T03:04:05.000+0100`) gives it, as UTC in
/// `NOW`'s format, so comment times compare as text; `raw` itself when it is neither.
pub fn comment_time(raw: &str) -> String {
    let parsed = chrono::DateTime::parse_from_rfc3339(raw).or_else(|_| chrono::DateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S%.f%z"));
    parsed.map_or_else(|_| raw.to_string(), |t| t.with_timezone(&chrono::Utc).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
}

const COLUMNS: &str = "id, source, place, item, kind, title, url, project, read_at,
    (SELECT COUNT(*) FROM comment_thread_comments c WHERE c.thread_id = comment_threads.id AND c.mine = 0 AND c.created_at > COALESCE(comment_threads.read_at, '')),
    (SELECT MAX(created_at) FROM comment_thread_comments c WHERE c.thread_id = comment_threads.id)";

fn thread_row(r: &Row) -> rusqlite::Result<CommentThread> {
    let [source, place, item, kind, title, url, project] = read_texts(r, 1)?;
    Ok(CommentThread { id: r.get(0)?, source, place, item, kind, title, url, project, read_at: r.get(8)?, unread: r.get(9)?, last_comment_at: r.get(10)? })
}

/// The `N` text columns of row `r` from column `first` on.
fn read_texts<const N: usize>(r: &Row, first: usize) -> rusqlite::Result<[String; N]> {
    let mut texts: [String; N] = std::array::from_fn(|_| String::new());
    for (i, text) in texts.iter_mut().enumerate() {
        *text = r.get(first + i)?;
    }
    Ok(texts)
}

fn threads_where(conn: &Connection, filter: &str, args: impl rusqlite::Params) -> Result<Vec<CommentThread>, String> {
    let mut stmt = conn.prepare(&format!("SELECT {COLUMNS} FROM comment_threads WHERE {filter} ORDER BY id")).map_err(err)?;
    let rows = stmt.query_map(args, thread_row).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// The threads not ended, oldest first.
pub fn open_comment_threads(conn: &Connection) -> Result<Vec<CommentThread>, String> {
    threads_where(conn, "ended_at IS NULL", [])
}

pub fn comment_thread(conn: &Connection, id: i64) -> Result<CommentThread, String> {
    threads_where(conn, "id = ?1", [id])?.pop().ok_or_else(|| "That comment thread is gone.".into())
}

/// The thread's comments, oldest first.
pub fn comment_thread_comments(conn: &Connection, id: i64) -> Result<Vec<ThreadComment>, String> {
    let mut stmt = conn
        .prepare("SELECT comment_id, author, mine, body, url, created_at FROM comment_thread_comments WHERE thread_id = ?1 ORDER BY created_at, comment_id")
        .map_err(err)?;
    let rows = stmt.query_map([id], |r| Ok(ThreadComment { id: r.get(0)?, author: r.get(1)?, mine: r.get(2)?, body: r.get(3)?, url: r.get(4)?, created_at: r.get(5)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Marks the thread's comments read: its read marker moves to its newest comment, never back.
pub fn read_comment_thread(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE comment_threads SET read_at = NULLIF(MAX(COALESCE(read_at, ''),
            COALESCE((SELECT MAX(created_at) FROM comment_thread_comments WHERE thread_id = ?1), '')), '') WHERE id = ?1",
        [id],
    )
    .map(drop)
    .map_err(err)
}

/// Closes the thread's tab, its comments read, until a newer comment from someone else opens it again.
pub fn end_comment_thread(conn: &Connection, id: i64) -> Result<(), String> {
    read_comment_thread(conn, id)?;
    conn.execute(&format!("UPDATE comment_threads SET ended_at = {NOW} WHERE id = ?1"), [id]).map(drop).map_err(err)
}

/// Opens the ended thread again if it holds a comment from someone else created after its read marker.
pub fn reopen_comment_thread(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE comment_threads SET ended_at = NULL WHERE id = ?1 AND ended_at IS NOT NULL AND EXISTS (SELECT 1 FROM
            comment_thread_comments c WHERE c.thread_id = ?1 AND c.mine = 0 AND c.created_at > COALESCE(comment_threads.read_at, ''))",
        [id],
    )
    .map(drop)
    .map_err(err)
}

/// Saves what a poll found of `found`, through Harness project `project`. An item with no thread gets one only for a
/// comment from someone else created after `since`, the poll's last look, which is then where its read marker starts;
/// an item with one gets its title and comments as they are now, and opens again if it was ended and has a newer
/// comment from someone else.
pub fn record_found_item(conn: &Connection, project: &str, found: &FoundItem, since: &str) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let Some(id) = find_or_add_thread(&tx, project, found, since)? else { return Ok(()) };
    replace_comments(&tx, id, &found.comments)?;
    reopen_comment_thread(&tx, id)?;
    tx.commit().map_err(err)
}

/// The id of the thread of `found`'s item, its title and link brought up to date; a new thread when it has none and
/// someone else commented after `since`; else None.
fn find_or_add_thread(conn: &Connection, project: &str, found: &FoundItem, since: &str) -> Result<Option<i64>, String> {
    match find_thread_id(conn, found)? {
        Some(id) => {
            conn.execute("UPDATE comment_threads SET title = ?2, url = ?3 WHERE id = ?1", params![id, found.title, found.url]).map_err(err)?;
            Ok(Some(id))
        }
        None if has_comment_from_others_after(found, since) => add_comment_thread(conn, project, found, since).map(Some),
        None => Ok(None),
    }
}

/// The id of the thread of `found`'s item; None while it has none.
fn find_thread_id(conn: &Connection, found: &FoundItem) -> Result<Option<i64>, String> {
    conn.query_row("SELECT id FROM comment_threads WHERE source = ?1 AND place = ?2 AND item = ?3", params![found.source, found.place, found.item], |r| r.get(0))
        .optional()
        .map_err(err)
}

/// Whether someone other than the user commented on `found` after `since`.
fn has_comment_from_others_after(found: &FoundItem, since: &str) -> bool {
    found.comments.iter().any(|c| !c.mine && c.created_at.as_str() > since)
}

fn add_comment_thread(conn: &Connection, project: &str, found: &FoundItem, read_at: &str) -> Result<i64, String> {
    conn.execute(
        &format!(
            "INSERT INTO comment_threads (source, place, item, kind, title, url, project, created_at, read_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, {NOW}, ?8)"
        ),
        params![found.source, found.place, found.item, found.kind, found.title, found.url, project, read_at],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

/// Makes the thread's comments `comments`: edited ones take their new text, deleted ones go.
fn replace_comments(conn: &Connection, id: i64, comments: &[ThreadComment]) -> Result<(), String> {
    let ids = serde_json::to_string(&comments.iter().map(|c| &c.id).collect::<Vec<_>>()).map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM comment_thread_comments WHERE thread_id = ?1 AND comment_id NOT IN (SELECT value FROM json_each(?2))", params![id, ids]).map_err(err)?;
    for c in comments {
        conn.execute(
            "INSERT INTO comment_thread_comments (thread_id, comment_id, author, mine, body, url, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (thread_id, comment_id) DO UPDATE SET author = excluded.author, mine = excluded.mine, body = excluded.body, url = excluded.url",
            params![id, c.id, c.author, c.mine, c.body, c.url, c.created_at],
        )
        .map_err(err)?;
    }
    Ok(())
}

/// The time now in `NOW`'s format, as SQLite gives it: where the next poll's look starts.
pub fn database_now(conn: &Connection) -> Result<String, String> {
    conn.query_row(&format!("SELECT {NOW}"), [], |r| r.get(0)).map_err(err)
}
