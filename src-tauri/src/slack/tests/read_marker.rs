use std::collections::HashMap;

use serde_json::json;

use super::super::read_marker::{tab_marker, thread_read, wants_channel_marker, ThreadRead};
use crate::db::SlackThread;

fn tab(direct: bool, in_thread: bool, holds_thread_replies: bool) -> SlackThread {
    SlackThread {
        id: 1,
        channel: "C1".into(),
        channel_name: "#general".into(),
        thread_ts: "1.000001".into(),
        reply_to: "thread".into(),
        in_thread,
        direct,
        permalink: String::new(),
        triaged: true,
        triage_error: None,
        unread: 0,
        projects: vec![],
        agent_item: None,
        seen_ts: None,
        mention_only: false,
        mentions: 0,
        read_ts: None,
        holds_thread_replies,
    }
}

fn channels() -> HashMap<String, String> {
    HashMap::from([("C1".to_string(), "5.000000".to_string())])
}

fn thread(marker: Option<&str>, has_replies: bool) -> ThreadRead {
    ThreadRead { marker: marker.map(String::from), has_replies }
}

#[test]
fn a_threads_marker_and_replies_come_from_its_first_message() {
    let v = json!({ "messages": [{ "ts": "1.000001", "reply_count": 2, "last_read": "2.000000" }, { "ts": "3.000000" }] });
    assert_eq!(thread_read(&v, "1.000001"), thread(Some("2.000000"), true));
    assert_eq!(thread_read(&json!({ "messages": [{ "ts": "1.000001" }] }), "1.000001"), thread(None, false));
    assert_eq!(thread_read(&json!({ "messages": [{ "ts": "1.000001", "last_read": "" }] }), "1.000001"), thread(None, false));
    // Read after its newest reply, the answer holds only the first message, whose count still tells of the reply.
    assert_eq!(thread_read(&json!({ "messages": [{ "ts": "1.000001", "reply_count": 1 }] }), "1.000001"), thread(None, true));
}

#[test]
fn a_direct_messages_main_tab_and_a_channel_tab_without_thread_replies_take_the_channels_marker() {
    assert_eq!(tab_marker(&tab(true, false, false), true, None, &channels()).as_deref(), Some("5.000000"));
    assert_eq!(tab_marker(&tab(false, false, false), true, None, &channels()).as_deref(), Some("5.000000"));
    assert_eq!(tab_marker(&tab(false, false, true), true, None, &channels()), None);
    assert!(!wants_channel_marker(&tab(false, false, true), true));
    assert_eq!(tab_marker(&tab(true, false, false), true, None, &HashMap::new()), None);
}

#[test]
fn a_thread_tab_takes_its_threads_marker_and_never_the_channels() {
    assert_eq!(tab_marker(&tab(false, true, false), false, Some(&thread(Some("2.000000"), true)), &channels()).as_deref(), Some("2.000000"));
    assert_eq!(tab_marker(&tab(true, true, false), false, Some(&thread(None, false)), &channels()), None);
    assert!(!wants_channel_marker(&tab(true, true, false), false));
}

#[test]
fn a_mention_tab_keeping_to_its_thread_takes_the_channels_marker_only_while_the_thread_has_no_replies() {
    let mention = tab(false, false, false);
    assert_eq!(tab_marker(&mention, false, Some(&thread(None, false)), &channels()).as_deref(), Some("5.000000"));
    assert_eq!(tab_marker(&mention, false, Some(&thread(None, true)), &channels()), None);
    assert_eq!(tab_marker(&mention, false, Some(&thread(Some("2.000000"), true)), &channels()).as_deref(), Some("2.000000"));
    assert_eq!(tab_marker(&tab(false, false, true), false, Some(&thread(None, false)), &channels()), None);
}
