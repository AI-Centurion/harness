//! The messages of each Slack thread (db/slack.rs), saved as the poller reads them. Owner only, like their threads.

use serde::de::DeserializeOwned;

use super::*;

/// A message in a thread. `mention`: the one that mentioned the user. `files`: the images attached to it.
/// `forwarded`: the messages it forwards.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SlackMessage {
    pub ts: String,
    pub user: String,
    pub name: String,
    pub text: String,
    pub mention: bool,
    pub files: Vec<SlackFile>,
    pub forwarded: Vec<ForwardedSlackMessage>,
}

/// An image attached to a Slack message: Slack's file id, its name and type, and `url_private`, which only the
/// signed-in user's token downloads (src-tauri/src/slack/images.rs).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SlackFile {
    pub id: String,
    pub name: String,
    pub mimetype: String,
    pub url: String,
}

/// A message someone forwarded, as the card in the message that forwards it shows it. `ts` is when the author wrote it;
/// `source` is where, such as `Thread in #general`. Both are empty when Slack does not say.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ForwardedSlackMessage {
    pub author: String,
    pub ts: String,
    pub source: String,
    pub text: String,
}

/// Saves the messages not saved yet, counting each new one as unread unless the user `me` sent it, or from Slack's
/// marker while the thread has one (db/slack_read.rs); returns how many were new.
pub fn add_slack_messages(conn: &Connection, thread: i64, me: &str, messages: &[SlackMessage]) -> Result<usize, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let (mut added, mut unread) = (0, 0);
    for m in messages {
        let new = insert_message(&tx, thread, m, "DO NOTHING")?;
        added += new;
        if m.user != me {
            unread += new;
        }
    }
    tx.execute("UPDATE slack_threads SET unread = unread + ?2 WHERE id = ?1", params![thread, unread as i64]).map_err(err)?;
    count_slack_unread(&tx, thread, me)?;
    tx.commit().map_err(err)?;
    Ok(added)
}

/// Inserts `m` into `thread`, or does `when_saved` if the thread already holds it; returns how many rows changed.
fn insert_message(conn: &Connection, thread: i64, m: &SlackMessage, when_saved: &str) -> Result<usize, String> {
    let (files, forwarded) = (json(&m.files)?, json(&m.forwarded)?);
    conn.execute(
        &format!(
            "INSERT INTO slack_messages (thread_id, ts, user, name, text, mention, files, forwarded)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT (thread_id, ts) {when_saved}"
        ),
        params![thread, m.ts, m.user, m.name, m.text, m.mention, files, forwarded],
    )
    .map_err(err)
}

fn json<T: Serialize>(list: &[T]) -> Result<String, String> {
    serde_json::to_string(list).map_err(|e| e.to_string())
}

/// Whether the messages `thread` saved before Harness kept forwarded messages still have to be read again for them.
pub fn slack_forwards_missing(conn: &Connection, thread: i64) -> Result<bool, String> {
    conn.query_row("SELECT forwards_missing FROM slack_threads WHERE id = ?1", [thread], |r| r.get(0)).map_err(err)
}

/// Saves the forwarded messages found by reading `thread` again: adds the messages left out before, and gives those
/// already saved what they forward. None counts as unread, as they are not the thread's newest.
pub fn add_missing_slack_forwards(conn: &Connection, thread: i64, messages: &[SlackMessage]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    for m in messages {
        insert_message(&tx, thread, m, "DO UPDATE SET forwarded = excluded.forwarded")?;
    }
    tx.execute("UPDATE slack_threads SET forwards_missing = 0 WHERE id = ?1", [thread]).map_err(err)?;
    tx.commit().map_err(err)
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

/// The oldest saved message's ts.
pub fn earliest_slack_ts(conn: &Connection, thread: i64) -> Result<Option<String>, String> {
    conn.query_row("SELECT MIN(ts) FROM slack_messages WHERE thread_id = ?1", [thread], |r| r.get(0)).map_err(err)
}

/// The thread's messages, oldest first.
pub fn slack_messages(conn: &Connection, thread: i64) -> Result<Vec<SlackMessage>, String> {
    let mut stmt = conn.prepare("SELECT ts, user, name, text, mention, files, forwarded FROM slack_messages WHERE thread_id = ?1 ORDER BY ts").map_err(err)?;
    let rows = stmt.query_map([thread], read_slack_message).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// A `slack_messages` row of ts, user, name, text, mention, files and forwarded.
fn read_slack_message(r: &rusqlite::Row) -> rusqlite::Result<SlackMessage> {
    Ok(SlackMessage {
        ts: r.get(0)?,
        user: r.get(1)?,
        name: r.get(2)?,
        text: r.get(3)?,
        mention: r.get(4)?,
        files: list(r.get(5)?),
        forwarded: list(r.get(6)?),
    })
}

/// A JSON array column's items, or none when it cannot be read.
fn list<T: DeserializeOwned>(json: String) -> Vec<T> {
    serde_json::from_str(&json).unwrap_or_default()
}
