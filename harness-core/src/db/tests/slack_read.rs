use super::*;

fn tab(conn: &Connection) -> i64 {
    add_slack_thread(conn, &NewSlackThread { channel: "C1", channel_name: "general", thread_ts: "1.000001", in_thread: true, direct: false, permalink: "" }).unwrap()
}

fn msg(ts: &str, user: &str) -> SlackMessage {
    SlackMessage { ts: ts.into(), user: user.into(), name: user.into(), text: format!("at {ts}"), mention: false, files: vec![], forwarded: vec![] }
}

fn unread_and_read_ts(conn: &Connection, id: i64) -> (i64, Option<String>) {
    let t = slack_thread(conn, id).unwrap();
    (t.unread, t.read_ts)
}

#[test]
fn without_slacks_marker_a_tab_counts_what_came_since_it_was_open_and_has_no_read_position() {
    let conn = open(":memory:").unwrap();
    let id = tab(&conn);
    add_slack_messages(&conn, id, "U0ME", &[msg("1.000001", "U1"), msg("2.000000", "U1")]).unwrap();
    read_slack_thread(&conn, id).unwrap();
    add_slack_messages(&conn, id, "U0ME", &[msg("3.000000", "U1")]).unwrap();
    assert_eq!(unread_and_read_ts(&conn, id), (1, None));
}

#[test]
fn slacks_marker_counts_the_messages_from_others_after_it() {
    let conn = open(":memory:").unwrap();
    let id = tab(&conn);
    add_slack_messages(&conn, id, "U0ME", &[msg("1.000001", "U1"), msg("2.000000", "U1"), msg("3.000000", "U0ME"), msg("4.000000", "U2")]).unwrap();
    assert_eq!(slack_thread(&conn, id).unwrap().unread, 3);
    set_slack_read_marker(&conn, id, "1.000001", "U0ME").unwrap();
    assert_eq!(unread_and_read_ts(&conn, id), (2, Some("1.000001".into())));
    set_slack_read_marker(&conn, id, "4.000000", "U0ME").unwrap();
    assert_eq!(unread_and_read_ts(&conn, id), (0, Some("4.000000".into())));
    add_slack_messages(&conn, id, "U0ME", &[msg("5.000000", "U1")]).unwrap();
    assert_eq!(slack_thread(&conn, id).unwrap().unread, 1);
}

#[test]
fn what_was_open_in_harness_counts_as_read_beside_slacks_marker_and_never_moves_back() {
    let conn = open(":memory:").unwrap();
    let id = tab(&conn);
    add_slack_messages(&conn, id, "U0ME", &[msg("1.000001", "U1"), msg("2.000000", "U1")]).unwrap();
    read_slack_thread(&conn, id).unwrap();
    add_slack_messages(&conn, id, "U0ME", &[msg("3.000000", "U1")]).unwrap();
    set_slack_read_marker(&conn, id, "1.000001", "U0ME").unwrap();
    assert_eq!(unread_and_read_ts(&conn, id), (1, Some("2.000000".into())));
    read_slack_thread(&conn, id).unwrap();
    assert_eq!(unread_and_read_ts(&conn, id), (0, Some("3.000000".into())));
}

#[test]
fn a_tab_found_to_hold_thread_replies_drops_its_marker_once() {
    let conn = open(":memory:").unwrap();
    let id = tab(&conn);
    set_slack_read_marker(&conn, id, "1.000001", "U0ME").unwrap();
    set_slack_thread_replies(&conn, id).unwrap();
    assert_eq!(slack_thread(&conn, id).unwrap().holds_thread_replies, true);
    assert_eq!(slack_thread(&conn, id).unwrap().read_ts, None);
    set_slack_read_marker(&conn, id, "2.000000", "U0ME").unwrap();
    set_slack_thread_replies(&conn, id).unwrap();
    assert_eq!(slack_thread(&conn, id).unwrap().read_ts.as_deref(), Some("2.000000"));
}
