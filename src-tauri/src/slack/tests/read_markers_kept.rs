//! The poll keeping Slack's read marker for each tab (poll.rs `catch_up`, `add_to`; read_marker.rs), with Slack's
//! answers given by the test (api.rs `FAKE_SLACK`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Mutex;

use serde_json::{json, Value};

use super::super::api::FAKE_SLACK;
use super::super::message::Me;
use super::super::poll::{add_to, catch_up, channels_wanting_markers, keep_marker};
use super::super::read::Newer;
use super::super::read_marker::{channel_markers, ThreadRead};
use super::super::search::Hit;
use crate::db::{self, NewSlackThread, SlackMessage, SlackThread, REPLY_CHANNEL};
use crate::{with_db, Db};

/// Answers each Slack method with `answers` (an error when it has none) and returns the configs asked, in order.
fn answer_slack(answers: Vec<(&'static str, Value)>) -> Rc<RefCell<Vec<String>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let seen = asked.clone();
    let answer = move |config: &str| {
        seen.borrow_mut().push(config.to_string());
        let found = answers.iter().find(|(method, _)| config.contains(&format!("https://slack.com/api/{method}\"")));
        Ok(found.map_or(json!({ "ok": false, "error": "unknown_method" }), |(_, v)| v.clone()).to_string().into_bytes())
    };
    FAKE_SLACK.with_borrow_mut(|fake| *fake = Some(Box::new(answer)));
    asked
}

fn calls_to(asked: &Rc<RefCell<Vec<String>>>, method: &str) -> usize {
    asked.borrow().iter().filter(|c| c.contains(&format!("api/{method}\""))).count()
}

fn me() -> Me {
    Me { id: "U0ME".into(), groups: vec![] }
}

fn memory_db() -> Db {
    Mutex::new(db::open(":memory:").unwrap())
}

fn add_tab(db: &Db, channel: &str, in_thread: bool, direct: bool) -> SlackThread {
    let new = NewSlackThread { channel, channel_name: "general", thread_ts: "1.000001", in_thread, direct, permalink: "" };
    with_db(db, |c| db::add_slack_thread(c, &new).and_then(|id| db::slack_thread(c, id))).unwrap()
}

fn follow_channel(db: &Db, t: &SlackThread) -> SlackThread {
    with_db(db, |c| db::set_slack_triage(c, t.id, &[], REPLY_CHANNEL, false).and_then(|_| db::slack_thread(c, t.id))).unwrap()
}

fn tab(db: &Db, id: i64) -> SlackThread {
    with_db(db, |c| db::slack_thread(c, id)).unwrap()
}

fn message(ts: &str, user: &str) -> Value {
    json!({ "ts": ts, "user": user, "text": format!("at {ts}"), "user_profile": { "display_name": user } })
}

fn saved(db: &Db, id: i64) -> Vec<String> {
    with_db(db, |c| db::slack_messages(c, id)).unwrap().into_iter().map(|m| m.ts).collect()
}

#[test]
fn a_thread_tab_keeps_the_marker_on_its_threads_first_message_and_counts_unread_from_it() {
    let db = memory_db();
    let t = add_tab(&db, "C1", true, false);
    let first = json!({ "ts": "1.000001", "user": "U1", "text": "start", "reply_count": 2, "last_read": "2.000000", "user_profile": { "display_name": "U1" } });
    let asked = answer_slack(vec![("conversations.replies", json!({ "ok": true, "messages": [first, message("2.000000", "U1"), message("3.000000", "U1")] }))]);
    catch_up(&db, "token", &me(), &t, &HashMap::new()).unwrap();
    let t = tab(&db, t.id);
    assert_eq!((t.read_ts.as_deref(), t.unread, t.holds_thread_replies), (Some("2.000000"), 1, false));
    assert_eq!(saved(&db, t.id), ["1.000001", "2.000000", "3.000000"]);
    assert!(asked.borrow()[0].contains("oldest=1.000001"));
    assert_eq!((calls_to(&asked, "conversations.replies"), calls_to(&asked, "conversations.info")), (1, 0));
}

#[test]
fn a_mention_tab_whose_thread_has_replies_but_no_marker_takes_no_channel_marker() {
    let db = memory_db();
    let t = add_tab(&db, "C1", false, false);
    answer_slack(vec![("conversations.replies", json!({ "ok": true, "messages": [message("1.000001", "U1"), message("2.000000", "U1")] }))]);
    let channels = HashMap::from([("C1".to_string(), "9.000000".to_string())]);
    catch_up(&db, "token", &me(), &t, &channels).unwrap();
    let t = tab(&db, t.id);
    assert_eq!((t.read_ts, t.unread, t.holds_thread_replies), (None, 2, true));
}

#[test]
fn a_mention_tab_whose_thread_has_no_replies_takes_its_channels_marker() {
    let db = memory_db();
    let t = add_tab(&db, "C1", false, false);
    answer_slack(vec![("conversations.replies", json!({ "ok": true, "messages": [message("1.000001", "U1")] }))]);
    let channels = HashMap::from([("C1".to_string(), "1.000001".to_string())]);
    catch_up(&db, "token", &me(), &t, &channels).unwrap();
    let t = tab(&db, t.id);
    assert_eq!((t.read_ts.as_deref(), t.unread, t.holds_thread_replies), (Some("1.000001"), 0, false));
}

#[test]
fn a_tab_following_a_channel_reads_its_history_after_its_newest_message_and_takes_the_channels_marker() {
    let db = memory_db();
    let t = follow_channel(&db, &add_tab(&db, "C1", false, false));
    with_db(&db, |c| db::add_slack_messages(c, t.id, "U0ME", &[SlackMessage { ts: "1.000001".into(), user: "U1".into(), name: "ann".into(), text: "hi".into(), mention: false, files: vec![], forwarded: vec![] }])).unwrap();
    let asked = answer_slack(vec![("conversations.history", json!({ "ok": true, "messages": [message("3.000000", "U1"), message("2.000000", "U0ME")] }))]);
    let channels = HashMap::from([("C1".to_string(), "1.500000".to_string())]);
    catch_up(&db, "token", &me(), &t, &channels).unwrap();
    let t = tab(&db, t.id);
    assert_eq!((t.read_ts.as_deref(), t.unread), (Some("1.500000"), 1));
    assert!(asked.borrow()[0].contains("oldest=1.000001"));
    assert_eq!(calls_to(&asked, "conversations.replies"), 0);
}

#[test]
fn a_tab_slack_gives_no_marker_keeps_the_one_it_had() {
    let db = memory_db();
    let t = add_tab(&db, "C1", true, false);
    with_db(&db, |c| db::set_slack_read_marker(c, t.id, "1.000001", "U0ME")).unwrap();
    answer_slack(vec![("conversations.replies", json!({ "ok": true, "messages": [message("1.000001", "U1")] }))]);
    catch_up(&db, "token", &me(), &tab(&db, t.id), &HashMap::new()).unwrap();
    assert_eq!(tab(&db, t.id).read_ts.as_deref(), Some("1.000001"));
}

#[test]
fn a_marker_that_cannot_be_saved_leaves_the_messages_saved_and_catching_up_going() {
    let db = memory_db();
    let t = add_tab(&db, "C1", true, false);
    with_db(&db, |c| c.execute_batch("CREATE TRIGGER no_marker BEFORE UPDATE OF slack_read_ts ON slack_threads BEGIN SELECT RAISE(ABORT, 'no'); END;").map_err(|e| e.to_string())).unwrap();
    let first = json!({ "ts": "1.000001", "user": "U1", "text": "start", "last_read": "1.000001", "user_profile": { "display_name": "U1" } });
    answer_slack(vec![("conversations.replies", json!({ "ok": true, "messages": [first] }))]);
    assert_eq!(catch_up(&db, "token", &me(), &t, &HashMap::new()), Ok(()));
    assert_eq!((saved(&db, t.id), tab(&db, t.id).read_ts), (vec!["1.000001".to_string()], None));
}

#[test]
fn a_tab_slack_refuses_to_read_fails_to_catch_up() {
    let db = memory_db();
    let t = add_tab(&db, "C1", true, false);
    answer_slack(vec![]);
    assert_eq!(catch_up(&db, "token", &me(), &t, &HashMap::new()), Err("Slack refused conversations.replies: unknown_method".into()));
}

#[test]
fn a_tab_missing_its_forwards_reads_them_once_and_a_failure_is_only_logged() {
    let db = memory_db();
    let t = add_tab(&db, "C1", true, false);
    let missing = |db: &Db| with_db(db, |c| db::slack_forwards_missing(c, t.id)).unwrap();
    let set_missing = |db: &Db| with_db(db, |c| c.execute("UPDATE slack_threads SET forwards_missing = 1", []).map(|_| ()).map_err(|e| e.to_string())).unwrap();
    set_missing(&db);
    let asked = answer_slack(vec![("conversations.replies", json!({ "ok": true, "messages": [message("1.000001", "U1")] }))]);
    catch_up(&db, "token", &me(), &t, &HashMap::new()).unwrap();
    assert!(!missing(&db));
    assert_eq!(calls_to(&asked, "conversations.replies"), 2);
    set_missing(&db);
    let failing = std::cell::Cell::new(0);
    let answer = move |config: &str| {
        failing.set(failing.get() + 1);
        let v = if failing.get() == 1 { json!({ "ok": true, "messages": [] }) } else { json!({ "ok": false, "error": "fatal" }) };
        let _ = config;
        Ok(v.to_string().into_bytes())
    };
    FAKE_SLACK.with_borrow_mut(|fake| *fake = Some(Box::new(answer)));
    assert_eq!(catch_up(&db, "token", &me(), &t, &HashMap::new()), Ok(()));
    assert!(missing(&db));
}

#[test]
fn a_thread_reply_put_in_a_tab_following_a_channel_drops_the_channels_marker() {
    let db = memory_db();
    let t = follow_channel(&db, &add_tab(&db, "C1", false, false));
    with_db(&db, |c| db::set_slack_read_marker(c, t.id, "1.000001", "U0ME")).unwrap();
    with_db(&db, |c| db::end_slack_thread(c, t.id)).unwrap();
    answer_slack(vec![("conversations.history", json!({ "ok": true, "messages": [] }))]);
    let reply = Hit { channel: "C1".into(), channel_name: "general".into(), direct: false, ts: "2.000000".into(), thread_ts: "1.000001".into(), in_thread: true, permalink: String::new(), raw: message("2.000000", "U1") };
    add_to(&db, "token", &me(), &t, &reply).unwrap();
    let t = tab(&db, t.id);
    assert_eq!((t.holds_thread_replies, t.read_ts, saved(&db, t.id)), (true, None, vec!["2.000000".to_string()]));
    assert!(with_db(&db, db::open_slack_threads).unwrap().iter().any(|o| o.id == t.id));
}

#[test]
fn a_message_outside_a_thread_put_in_a_tab_keeps_its_marker() {
    let db = memory_db();
    let t = follow_channel(&db, &add_tab(&db, "C1", false, false));
    with_db(&db, |c| db::set_slack_read_marker(c, t.id, "1.000001", "U0ME")).unwrap();
    answer_slack(vec![("conversations.history", json!({ "ok": true, "messages": [] }))]);
    let hit = Hit { channel: "C1".into(), channel_name: "general".into(), direct: false, ts: "2.000000".into(), thread_ts: "2.000000".into(), in_thread: false, permalink: String::new(), raw: message("2.000000", "U1") };
    add_to(&db, "token", &me(), &t, &hit).unwrap();
    let t = tab(&db, t.id);
    assert_eq!((t.holds_thread_replies, t.read_ts.as_deref(), t.unread), (false, Some("1.000001"), 1));
}

#[test]
fn a_thread_reply_put_in_a_thread_tab_leaves_it_a_thread_tab() {
    let db = memory_db();
    let t = add_tab(&db, "C1", true, false);
    answer_slack(vec![("conversations.replies", json!({ "ok": true, "messages": [] }))]);
    let reply = Hit { channel: "C1".into(), channel_name: "general".into(), direct: false, ts: "2.000000".into(), thread_ts: "1.000001".into(), in_thread: true, permalink: String::new(), raw: message("2.000000", "U1") };
    add_to(&db, "token", &me(), &t, &reply).unwrap();
    assert!(!tab(&db, t.id).holds_thread_replies);
}

#[test]
fn a_tab_that_cannot_catch_up_takes_no_hit() {
    let db = memory_db();
    let t = add_tab(&db, "C1", true, false);
    answer_slack(vec![]);
    let hit = Hit { channel: "C1".into(), channel_name: "general".into(), direct: false, ts: "2.000000".into(), thread_ts: "1.000001".into(), in_thread: true, permalink: String::new(), raw: message("2.000000", "U1") };
    assert!(add_to(&db, "token", &me(), &t, &hit).is_err());
    assert!(saved(&db, t.id).is_empty());
}

#[test]
fn only_the_tabs_taking_a_channels_marker_ask_for_it() {
    let db = memory_db();
    let direct_main = add_tab(&db, "D1", false, true);
    let thread = add_tab(&db, "C2", true, false);
    let following = follow_channel(&db, &add_tab(&db, "C3", false, false));
    let mention = add_tab(&db, "C4", false, false);
    let with_replies = add_tab(&db, "C5", false, false);
    with_db(&db, |c| db::set_slack_thread_replies(c, with_replies.id)).unwrap();
    let threads = [direct_main, thread, following, mention, tab(&db, with_replies.id)];
    assert_eq!(with_db(&db, |c| channels_wanting_markers(c, &threads)).unwrap(), ["D1", "C3", "C4"]);
}

#[test]
fn a_failed_lookup_of_whether_a_tab_follows_its_conversation_is_an_error() {
    let db = memory_db();
    let direct_main = add_tab(&db, "D1", false, true);
    with_db(&db, |c| c.execute_batch("DROP TABLE slack_threads;").map_err(|e| e.to_string())).unwrap();
    assert!(with_db(&db, |c| channels_wanting_markers(c, &[direct_main])).is_err());
}

#[test]
fn keeping_a_marker_after_finding_thread_replies_takes_the_threads_marker() {
    let db = memory_db();
    let t = add_tab(&db, "C1", false, false);
    with_db(&db, |c| db::set_slack_read_marker(c, t.id, "1.000001", "U0ME")).unwrap();
    let newer = Newer { messages: vec![], thread: Some(ThreadRead { marker: Some("2.000000".into()), has_replies: true }) };
    with_db(&db, |c| keep_marker(c, "U0ME", &t, false, &newer, &HashMap::new())).unwrap();
    let t = tab(&db, t.id);
    assert_eq!((t.holds_thread_replies, t.read_ts.as_deref()), (true, Some("2.000000")));
}

#[test]
fn a_failure_to_note_thread_replies_is_an_error() {
    let db = memory_db();
    let t = add_tab(&db, "C1", false, false);
    with_db(&db, |c| c.execute_batch("CREATE TRIGGER no_replies BEFORE UPDATE OF holds_thread_replies ON slack_threads BEGIN SELECT RAISE(ABORT, 'no'); END;").map_err(|e| e.to_string())).unwrap();
    let newer = Newer { messages: vec![], thread: Some(ThreadRead { marker: None, has_replies: true }) };
    assert!(with_db(&db, |c| keep_marker(c, "U0ME", &t, false, &newer, &HashMap::new())).is_err());
}

#[test]
fn channel_markers_are_asked_once_per_channel_up_to_twenty_a_poll_least_recently_asked_first() {
    let channels: Vec<String> = (0..25).map(|i| format!("CMAX{i:02}")).collect();
    let asked = answer_slack(vec![("conversations.info", json!({ "ok": true, "channel": { "last_read": "1.000000" } }))]);
    let mut twice = channels.clone();
    twice.extend(channels.clone());
    let markers = channel_markers("token", &twice);
    assert_eq!((markers.len(), calls_to(&asked, "conversations.info")), (20, 20));
    assert!(markers.contains_key("CMAX00") && !markers.contains_key("CMAX20"));
    let markers = channel_markers("token", &channels);
    assert!((20..25).all(|i| markers.contains_key(&format!("CMAX{i}"))));
    assert_eq!(markers.get("CMAX20").map(String::as_str), Some("1.000000"));
    assert!(asked.borrow()[0].contains("channel=CMAX00"));
}

#[test]
fn a_rate_limit_stops_asking_for_channel_markers_until_the_next_poll_and_other_failures_skip_one_channel() {
    let asked = answer_slack(vec![("conversations.info", json!({ "ok": false, "error": "ratelimited" }))]);
    assert!(channel_markers("token", &["CRATE1".into(), "CRATE2".into()]).is_empty());
    assert_eq!(calls_to(&asked, "conversations.info"), 1);
    let asked = answer_slack(vec![("conversations.info", json!({ "ok": false, "error": "channel_not_found" }))]);
    assert!(channel_markers("token", &["CFAIL1".into(), "CFAIL2".into()]).is_empty());
    assert_eq!(calls_to(&asked, "conversations.info"), 2);
    let asked = answer_slack(vec![("conversations.info", json!({ "ok": true, "channel": {} }))]);
    assert!(channel_markers("token", &["CNONE1".into()]).is_empty());
    assert_eq!(calls_to(&asked, "conversations.info"), 1);
}

#[test]
fn catching_up_one_tab_now_saves_its_messages_and_asks_no_channels_marker() {
    let db = memory_db();
    let workspace = super::super::store::Workspace { team_id: "T1".into(), team: "Acme".into(), url: String::new(), user_id: "U0ME".into(), user: "me".into(), expires_at: 0, scopes: vec![] };
    with_db(&db, |c| super::super::store::save(c, &workspace).map(|_| ())).unwrap();
    // The same user and groups the refresh tests keep, so running beside them changes nothing.
    *super::super::poll::LAST_ME.lock().unwrap() = Some(Me { id: "U0ME".into(), groups: vec!["S1".into()] });
    let t = add_tab(&db, "C1", false, true);
    let first = json!({ "ts": "1.000001", "user": "U1", "text": "start", "last_read": "1.000001", "user_profile": { "display_name": "U1" } });
    let asked = answer_slack(vec![("conversations.history", json!({ "ok": true, "messages": [first] }))]);
    super::super::poll::catch_up_now(&db, "token", &t).unwrap();
    assert_eq!(saved(&db, t.id), ["1.000001"]);
    assert_eq!((calls_to(&asked, "conversations.info"), tab(&db, t.id).read_ts), (0, None));
}
