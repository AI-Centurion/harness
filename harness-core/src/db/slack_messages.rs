//! The messages of each Slack thread (db/slack.rs), saved as the poller reads them. Owner only, like their threads.

use super::*;

/// A message in a thread. `mention`: the one that mentioned the user. `files`: the images attached to it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SlackMessage {
    pub ts: String,
    pub user: String,
    pub name: String,
    pub text: String,
    pub mention: bool,
    pub files: Vec<SlackFile>,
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

/// Saves the messages not saved yet, counting each new one as unread unless the user `me` sent it; returns how many
/// were new.
pub fn add_slack_messages(
    conn: &Connection,
    thread: i64,
    me: &str,
    messages: &[SlackMessage],
) -> Result<usize, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let (mut added, mut unread) = (0, 0);
    for m in messages {
        let new = tx
            .execute(
                "INSERT OR IGNORE INTO slack_messages (thread_id, ts, user, name, text, mention, files) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![thread, m.ts, m.user, m.name, m.text, m.mention, serde_json::to_string(&m.files).map_err(|e| e.to_string())?],
            )
            .map_err(err)?;
        added += new;
        if m.user != me {
            unread += new;
        }
    }
    tx.execute(
        "UPDATE slack_threads SET unread = unread + ?2 WHERE id = ?1",
        params![thread, unread as i64],
    )
    .map_err(err)?;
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
    conn.query_row(
        "SELECT MAX(ts) FROM slack_messages WHERE thread_id = ?1",
        [thread],
        |r| r.get(0),
    )
    .map_err(err)
}

/// The thread's messages, oldest first.
pub fn slack_messages(conn: &Connection, thread: i64) -> Result<Vec<SlackMessage>, String> {
    let mut stmt = conn.prepare("SELECT ts, user, name, text, mention, files FROM slack_messages WHERE thread_id = ?1 ORDER BY ts").map_err(err)?;
    let files = |json: String| serde_json::from_str(&json).unwrap_or_default();
    let rows = stmt.query_map([thread], |r| {
        Ok(SlackMessage {
            ts: r.get(0)?,
            user: r.get(1)?,
            name: r.get(2)?,
            text: r.get(3)?,
            mention: r.get(4)?,
            files: files(r.get(5)?),
        })
    });
    let messages = rows.map_err(err)?.collect::<Result<_, _>>().map_err(err);
    messages
}
