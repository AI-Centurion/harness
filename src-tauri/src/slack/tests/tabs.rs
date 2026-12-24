use serde_json::Value;

use super::super::poll::{follows_conversation, find_tab};
use super::super::search::Hit;
use crate::db::{self, NewSlackThread, REPLY_CHANNEL};

fn hit(channel: &str, ts: &str, thread_ts: &str, direct: bool) -> Hit {
    Hit {
        channel: channel.into(),
        channel_name: "ann".into(),
        direct,
        ts: ts.into(),
        thread_ts: thread_ts.into(),
        in_thread: ts != thread_ts,
        permalink: String::new(),
        raw: Value::Null,
    }
}

fn add(c: &rusqlite::Connection, h: &Hit) -> i64 {
    let new = NewSlackThread { channel: &h.channel, channel_name: &h.channel_name, thread_ts: &h.thread_ts, in_thread: h.in_thread, direct: h.direct, permalink: "" };
    db::add_slack_thread(c, &new).unwrap()
}

#[test]
fn a_direct_messages_messages_outside_threads_go_to_its_main_tab_even_once_ended() {
    let c = db::open(":memory:").unwrap();
    assert!(find_tab(&c, &hit("D1", "1.0", "1.0", true)).unwrap().is_none());
    let id = add(&c, &hit("D1", "1.0", "1.0", true));
    assert_eq!(find_tab(&c, &hit("D1", "2.0", "2.0", true)).unwrap().map(|t| t.id), Some(id));
    db::end_slack_thread(&c, id).unwrap();
    assert_eq!(find_tab(&c, &hit("D1", "4.0", "4.0", true)).unwrap().map(|t| t.id), Some(id));
}

#[test]
fn each_thread_of_a_direct_message_has_its_own_tab_apart_from_the_main_one() {
    let c = db::open(":memory:").unwrap();
    let main = add(&c, &hit("D1", "1.0", "1.0", true));
    let reply = hit("D1", "1.5", "1.0", true);
    assert!(find_tab(&c, &reply).unwrap().is_none());
    let thread = add(&c, &reply);
    assert_ne!(thread, main);
    assert_eq!(find_tab(&c, &hit("D1", "1.6", "1.0", true)).unwrap().map(|t| t.id), Some(thread));
    assert!(find_tab(&c, &hit("D1", "2.5", "2.0", true)).unwrap().is_none());
    assert_eq!(find_tab(&c, &hit("D1", "3.0", "3.0", true)).unwrap().map(|t| t.id), Some(main));
}

#[test]
fn a_channel_message_goes_to_its_thread_or_the_tab_that_follows_the_channel() {
    let c = db::open(":memory:").unwrap();
    let thread = add(&c, &hit("C1", "1.0", "1.0", false));
    assert_eq!(find_tab(&c, &hit("C1", "1.5", "1.0", false)).unwrap().map(|t| t.id), Some(thread));
    assert!(find_tab(&c, &hit("C1", "2.0", "2.0", false)).unwrap().is_none());
    db::set_slack_triage(&c, thread, &[], REPLY_CHANNEL, false).unwrap();
    assert_eq!(find_tab(&c, &hit("C1", "2.0", "2.0", false)).unwrap().map(|t| t.id), Some(thread));
    assert!(find_tab(&c, &hit("C1", "3.5", "3.0", false)).unwrap().is_none());
}

#[test]
fn only_a_direct_messages_main_tab_follows_the_whole_conversation() {
    let c = db::open(":memory:").unwrap();
    let (first, later) = (add(&c, &hit("D1", "1.0", "1.0", true)), add(&c, &hit("D1", "2.0", "2.0", true)));
    let thread = add(&c, &hit("D1", "1.5", "1.0", true));
    let follows = |id| follows_conversation(&c, &db::slack_thread(&c, id).unwrap()).unwrap();
    assert!(follows(first));
    assert!(!follows(later));
    assert!(!follows(thread));
    let channel = add(&c, &hit("C1", "1.0", "1.0", false));
    assert!(!follows(channel));
    db::set_slack_triage(&c, channel, &[], REPLY_CHANNEL, false).unwrap();
    assert!(follows(channel));
}

#[test]
fn only_a_reply_in_a_thread_is_kept_out_of_a_direct_messages_main_tab() {
    use super::super::read::is_thread_reply;
    use serde_json::json;
    assert!(is_thread_reply(&json!({ "ts": "1.5", "thread_ts": "1.0", "subtype": "thread_broadcast" })));
    assert!(!is_thread_reply(&json!({ "ts": "1.0", "thread_ts": "1.0" })));
    assert!(!is_thread_reply(&json!({ "ts": "2.0" })));
}
