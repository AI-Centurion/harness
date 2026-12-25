use serde_json::{json, Value};

use super::super::api::CallError;
use super::super::app_messages::{direct_messages, hits, next_turn, DirectMessage};
use super::super::message::Me;
use super::super::people::{known_app, look_up_app_from};
use super::super::poll::find_tab;
use super::super::search::Hit;
use crate::db::{self, NewSlackThread};

fn dm(channel: &str, with: &str) -> DirectMessage {
    DirectMessage { channel: channel.into(), with: with.into() }
}

fn read(messages: Value) -> Vec<Hit> {
    let me = Me { id: "U1".into(), groups: vec![] };
    let name = |id: &str| if id == "UAPP" { "watchdog".to_string() } else { id.to_string() };
    hits(&json!({ "ok": true, "messages": messages }), &dm("D1", "UAPP"), &me, "https://acme.slack.com/", &mut { name })
}

#[test]
fn a_message_from_an_app_is_a_direct_hit_under_the_apps_name_with_its_link() {
    let found = read(json!([{ "ts": "1700000001.000200", "user": "UAPP", "bot_id": "B1", "text": "Disk full" }]));
    let [h] = found.as_slice() else { panic!("one hit, not {found:?}") };
    assert_eq!((h.channel.as_str(), h.channel_name.as_str(), h.direct), ("D1", "watchdog", true));
    assert_eq!((h.thread_ts.as_str(), h.in_thread), ("1700000001.000200", false));
    assert_eq!(h.permalink, "https://acme.slack.com/archives/D1/p1700000001000200");
}

#[test]
fn a_message_in_a_thread_keeps_its_thread() {
    let found = read(json!([{ "ts": "2.2", "thread_ts": "1.1", "user": "UAPP", "text": "Fixed" }]));
    assert_eq!((found[0].thread_ts.as_str(), found[0].in_thread), ("1.1", true));
    assert_eq!(found[0].permalink, "https://acme.slack.com/archives/D1/p22?thread_ts=1.1&cid=D1");
}

#[test]
fn my_own_messages_and_empty_ones_are_left_out() {
    let found = read(json!([
        { "ts": "3.1", "user": "U1", "text": "help" },
        { "ts": "3.2", "user": "UAPP", "text": "" },
        { "ts": "3.3", "bot_id": "B1", "subtype": "bot_message", "username": "Watchdog", "text": "up" },
        { "ts": "3.4", "user": "UAPP", "text": "", "attachments": [{ "text": "only here" }] },
    ]));
    assert_eq!(found.iter().map(|h| h.ts.as_str()).collect::<Vec<_>>(), ["3.3", "3.4"]);
}

#[test]
fn an_apps_messages_share_one_tab() {
    let c = db::open(":memory:").unwrap();
    let found = read(json!([{ "ts": "4.1", "user": "UAPP", "text": "one" }, { "ts": "4.2", "user": "UAPP", "text": "two" }]));
    let h = &found[0];
    let new = NewSlackThread { channel: &h.channel, channel_name: &h.channel_name, thread_ts: &h.thread_ts, in_thread: h.in_thread, direct: h.direct, permalink: &h.permalink };
    let id = db::add_slack_thread(&c, &new).unwrap();
    assert_eq!(find_tab(&c, &found[1]).unwrap().map(|t| t.id), Some(id));
}

#[test]
fn direct_messages_with_deleted_accounts_are_left_out() {
    let v = json!({ "channels": [{ "id": "D1", "user": "UAPP" }, { "id": "D2", "user": "UGONE", "is_user_deleted": true }, { "id": "D3" }] });
    assert_eq!(direct_messages(&v), [dm("D1", "UAPP")]);
}

#[test]
fn apps_take_turns_when_there_are_more_than_one_poll_reads() {
    let apps: Vec<DirectMessage> = (0..20).map(|n| dm(&format!("D{n}"), "UAPP")).collect();
    assert_eq!(next_turn(&apps, 0), apps[..15]);
    assert_eq!(next_turn(&apps, 15), [&apps[15..], &apps[..10]].concat());
    assert_eq!(next_turn(&apps[..3], 3), apps[..3]);
    assert!(next_turn(&[], 7).is_empty());
}

#[test]
fn whether_a_user_is_an_app_is_kept_unless_slack_was_busy_or_out_of_reach() {
    look_up_app_from("UAPPKNOWN1", |_| Ok(json!({ "user": { "is_bot": true } })));
    look_up_app_from("UPERSON001", |_| Ok(json!({ "user": { "is_bot": false } })));
    look_up_app_from("UREFUSED01", |_| Err(CallError::Refused { method: "users.info".into(), reason: "user_not_found".into() }));
    look_up_app_from("UBUSY00001", |_| Err(CallError::Refused { method: "users.info".into(), reason: "ratelimited".into() }));
    look_up_app_from("UOFFLINE01", |_| Err(CallError::NoAnswer("Could not reach Slack.".into())));
    assert_eq!(["UAPPKNOWN1", "UPERSON001", "UREFUSED01", "UBUSY00001", "UOFFLINE01"].map(known_app), [Some(true), Some(false), Some(false), None, None]);
}

#[test]
fn a_failed_call_reads_as_a_sentence_and_only_a_rate_limit_is_one() {
    let refused = |reason: &str| CallError::Refused { method: "users.info".into(), reason: reason.into() };
    assert_eq!(String::from(refused("user_not_found")), "Slack refused users.info: user_not_found");
    assert_eq!(String::from(CallError::NoAnswer("Could not reach Slack.".into())), "Could not reach Slack.");
    assert!(refused("ratelimited").is_rate_limit());
    assert!(!refused("user_not_found").is_rate_limit());
    assert!(!CallError::NoAnswer("ratelimited".into()).is_rate_limit());
}
