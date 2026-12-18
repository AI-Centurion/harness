//! Slack threads that mention the user, their projects and their messages (src-tauri/src/slack/poll.rs). Only the
//! owner reads them: they are never part of a chat, so no guest sees them and no chat's Claude reads them.

use super::*;

/// Where a thread's replies go: into the thread, or to the conversation it is in.
pub const REPLY_THREAD: &str = "thread";
pub const REPLY_CHANNEL: &str = "channel";

/// A thread as its tab shows it. `triaged`: the Slack Triager has picked its projects and where replies go.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SlackThread {
    pub id: i64,
    pub channel: String,
    pub channel_name: String,
    pub thread_ts: String,
    pub reply_to: String,
    pub in_thread: bool,
    /// A direct or group message, where every message from someone else calls on the user.
    pub direct: bool,
    pub permalink: String,
    pub triaged: bool,
    pub triage_error: Option<String>,
    pub unread: i64,
    pub projects: Vec<String>,
}

/// A message in a thread. `mention`: the one that mentioned the user.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SlackMessage {
    pub ts: String,
    pub user: String,
    pub name: String,
    pub text: String,
    pub mention: bool,
}

/// What a new thread starts from.
pub struct NewSlackThread<'a> {
    pub channel: &'a str,
    pub channel_name: &'a str,
    pub thread_ts: &'a str,
    pub in_thread: bool,
    pub direct: bool,
    pub permalink: &'a str,
}

const COLUMNS: &str = "id, channel, channel_name, thread_ts, reply_to, in_thread, direct, permalink, triaged, triage_error, unread";

fn thread_row(r: &Row) -> rusqlite::Result<SlackThread> {
    Ok(SlackThread {
        id: r.get(0)?,
        channel: r.get(1)?,
        channel_name: r.get(2)?,
        thread_ts: r.get(3)?,
        reply_to: r.get(4)?,
        in_thread: r.get(5)?,
        direct: r.get(6)?,
        permalink: r.get(7)?,
        triaged: r.get(8)?,
        triage_error: r.get(9)?,
        unread: r.get(10)?,
        projects: vec![],
    })
}

fn with_projects(conn: &Connection, mut t: SlackThread) -> Result<SlackThread, String> {
    let mut stmt = conn.prepare("SELECT project FROM slack_thread_projects WHERE thread_id = ?1 ORDER BY rowid").map_err(err)?;
    t.projects = stmt.query_map([t.id], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    Ok(t)
}

fn threads_where(conn: &Connection, filter: &str, args: impl rusqlite::Params) -> Result<Vec<SlackThread>, String> {
    let mut stmt = conn.prepare(&format!("SELECT {COLUMNS} FROM slack_threads WHERE {filter} ORDER BY id")).map_err(err)?;
    let rows: Vec<SlackThread> = stmt.query_map(args, thread_row).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    rows.into_iter().map(|t| with_projects(conn, t)).collect()
}

/// The threads not ended, oldest first.
pub fn open_slack_threads(conn: &Connection) -> Result<Vec<SlackThread>, String> {
    threads_where(conn, "ended_at IS NULL", [])
}

/// The threads whose triager has not answered: none yet, or Harness quit while it ran.
pub fn untriaged_slack_threads(conn: &Connection) -> Result<Vec<SlackThread>, String> {
    threads_where(conn, "ended_at IS NULL AND triaged = 0", [])
}

pub fn slack_thread(conn: &Connection, id: i64) -> Result<SlackThread, String> {
    threads_where(conn, "id = ?1", [id])?.pop().ok_or_else(|| "That Slack thread is gone.".into())
}

/// The thread of `channel` that starts at `thread_ts`, ended or not.
pub fn find_slack_thread(conn: &Connection, channel: &str, thread_ts: &str) -> Result<Option<SlackThread>, String> {
    Ok(threads_where(conn, "channel = ?1 AND thread_ts = ?2", params![channel, thread_ts])?.pop())
}

/// The open thread of `channel` whose replies go to the channel, which follows every new message there.
pub fn channel_slack_thread(conn: &Connection, channel: &str) -> Result<Option<SlackThread>, String> {
    Ok(threads_where(conn, "channel = ?1 AND ended_at IS NULL AND reply_to = ?2", params![channel, REPLY_CHANNEL])?.pop())
}

/// Adds a thread, its replies going into the thread until the triager says otherwise; returns its id.
pub fn add_slack_thread(conn: &Connection, t: &NewSlackThread) -> Result<i64, String> {
    conn.execute(
        &format!(
            "INSERT INTO slack_threads (channel, channel_name, thread_ts, reply_to, in_thread, direct, permalink, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, {NOW})"
        ),
        params![t.channel, t.channel_name, t.thread_ts, REPLY_THREAD, t.in_thread, t.direct, t.permalink],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

/// Opens an ended thread again.
pub fn reopen_slack_thread(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("UPDATE slack_threads SET ended_at = NULL WHERE id = ?1", [id]).map(|_| ()).map_err(err)
}

pub fn end_slack_thread(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE slack_threads SET ended_at = {NOW}, unread = 0 WHERE id = ?1"), [id]).map(|_| ()).map_err(err)
}

pub fn read_slack_thread(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("UPDATE slack_threads SET unread = 0 WHERE id = ?1", [id]).map(|_| ()).map_err(err)
}

/// Saves the triager's answer: the thread's projects, in order, and where replies go.
pub fn set_slack_triage(conn: &Connection, id: i64, projects: &[String], reply_to: &str) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    tx.execute("DELETE FROM slack_thread_projects WHERE thread_id = ?1", [id]).map_err(err)?;
    for p in projects {
        tx.execute("INSERT OR IGNORE INTO slack_thread_projects (thread_id, project) VALUES (?1, ?2)", params![id, p]).map_err(err)?;
    }
    tx.execute("UPDATE slack_threads SET triaged = 1, triage_error = NULL, reply_to = ?2 WHERE id = ?1", params![id, reply_to]).map_err(err)?;
    tx.commit().map_err(err)
}

/// Notes that the triager failed; the thread keeps no projects and replies go where they went.
pub fn set_slack_triage_error(conn: &Connection, id: i64, error: &str) -> Result<(), String> {
    conn.execute("UPDATE slack_threads SET triaged = 1, triage_error = ?2 WHERE id = ?1", params![id, error]).map(|_| ()).map_err(err)
}

/// Saves the messages not saved yet, counting each new one as unread; returns how many were new.
pub fn add_slack_messages(conn: &Connection, thread: i64, messages: &[SlackMessage]) -> Result<usize, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let mut added = 0;
    for m in messages {
        added += tx
            .execute(
                "INSERT OR IGNORE INTO slack_messages (thread_id, ts, user, name, text, mention) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![thread, m.ts, m.user, m.name, m.text, m.mention],
            )
            .map_err(err)?;
    }
    tx.execute("UPDATE slack_threads SET unread = unread + ?2 WHERE id = ?1", params![thread, added as i64]).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(added)
}

/// Whether any thread of `channel` holds the message at `ts`, so a search that finds it again opens nothing.
pub fn slack_message_seen(conn: &Connection, channel: &str, ts: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM slack_messages m JOIN slack_threads t ON t.id = m.thread_id WHERE t.channel = ?1 AND m.ts = ?2)",
        params![channel, ts],
        |r| r.get(0),
    )
    .map_err(err)
}

/// The newest message's ts, which the next read of the thread starts after. Slack's ts are all ten digits, a dot and six
/// digits, so they sort as text.
pub fn latest_slack_ts(conn: &Connection, thread: i64) -> Result<Option<String>, String> {
    conn.query_row("SELECT MAX(ts) FROM slack_messages WHERE thread_id = ?1", [thread], |r| r.get(0)).map_err(err)
}

/// The thread's messages, oldest first.
pub fn slack_messages(conn: &Connection, thread: i64) -> Result<Vec<SlackMessage>, String> {
    let mut stmt = conn.prepare("SELECT ts, user, name, text, mention FROM slack_messages WHERE thread_id = ?1 ORDER BY ts").map_err(err)?;
    let rows = stmt.query_map([thread], |r| Ok(SlackMessage { ts: r.get(0)?, user: r.get(1)?, name: r.get(2)?, text: r.get(3)?, mention: r.get(4)? }));
    let messages = rows.map_err(err)?.collect::<Result<_, _>>().map_err(err);
    messages
}
