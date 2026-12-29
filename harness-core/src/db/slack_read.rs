//! How far the user has read each Slack tab (db/slack.rs): Slack's own marker (`last_read`), which the poll reads
//! (src-tauri/src/slack/read_marker.rs), and the newest message they have had open in Harness. While Slack gives a
//! marker, a tab's unread count is its messages from others after the later of the two; without one, it counts the
//! messages saved since the tab was last open (db/slack_messages.rs `add_slack_messages`).

use super::*;

/// Marks the tab's messages read: nothing unread, and its Harness position at its newest message, never moved back.
pub fn read_slack_thread(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE slack_threads SET unread = 0, harness_read_ts = NULLIF(MAX(COALESCE(harness_read_ts, ''),
            COALESCE((SELECT MAX(ts) FROM slack_messages WHERE thread_id = ?1), '')), '') WHERE id = ?1",
        [id],
    )
    .map(|_| ())
    .map_err(err)
}

/// Keeps `ts`, Slack's marker of how far the user has read the tab, and counts its unread messages from it.
pub fn set_slack_read_marker(conn: &Connection, id: i64, ts: &str, me: &str) -> Result<(), String> {
    conn.execute("UPDATE slack_threads SET slack_read_ts = ?2 WHERE id = ?1", params![id, ts]).map_err(err)?;
    count_slack_unread(conn, id, me)
}

/// Notes that the tab holds replies in the thread at its first message. Its marker so far, if it was its channel's,
/// says nothing about them, so it is dropped until the poll reads one that does.
pub fn set_slack_thread_replies(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("UPDATE slack_threads SET holds_thread_replies = 1, slack_read_ts = NULL WHERE id = ?1 AND holds_thread_replies = 0", [id])
        .map(|_| ())
        .map_err(err)
}

/// While the tab has Slack's marker, sets its unread count to its messages not from the user `me` after the later
/// of the marker and its Harness position.
pub(super) fn count_slack_unread(conn: &Connection, id: i64, me: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE slack_threads SET unread = (SELECT COUNT(*) FROM slack_messages m WHERE m.thread_id = slack_threads.id
            AND m.user <> ?2 AND m.ts > MAX(slack_threads.slack_read_ts, COALESCE(slack_threads.harness_read_ts, '')))
         WHERE id = ?1 AND slack_read_ts IS NOT NULL",
        params![id, me],
    )
    .map(|_| ())
    .map_err(err)
}
