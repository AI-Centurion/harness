//! The Slack messages the user reacted to with Harness's emoji that the poller has already put in a tab, by channel
//! and ts. Slack lists a reaction for as long as it stays on the message, so each is handled once.

use super::*;

/// Whether the reacted message at `ts` in `channel` was already put in its tab.
pub fn slack_reaction_handled(conn: &Connection, channel: &str, ts: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM slack_reactions_handled WHERE channel = ?1 AND ts = ?2)",
        params![channel, ts],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Records that the reacted message at `ts` in `channel` is in its tab; recording it again changes nothing.
pub fn mark_slack_reaction_handled(
    conn: &Connection,
    channel: &str,
    ts: &str,
) -> Result<(), String> {
    conn.execute(
        &format!("INSERT OR IGNORE INTO slack_reactions_handled VALUES (?1, ?2, {NOW})"),
        params![channel, ts],
    )
    .map(drop)
    .map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reaction_is_handled_once_marked_by_channel_and_ts() {
        let conn = open(":memory:").unwrap();
        assert!(!slack_reaction_handled(&conn, "C1", "1.1").unwrap());
        mark_slack_reaction_handled(&conn, "C1", "1.1").unwrap();
        mark_slack_reaction_handled(&conn, "C1", "1.1").unwrap();
        assert!(slack_reaction_handled(&conn, "C1", "1.1").unwrap());
        assert!(!slack_reaction_handled(&conn, "C2", "1.1").unwrap());
        assert!(!slack_reaction_handled(&conn, "C1", "1.2").unwrap());
    }
}
