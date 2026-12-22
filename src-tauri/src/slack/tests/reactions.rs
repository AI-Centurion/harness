use serde_json::{json, Value};

use super::super::reactions::{as_hit, new_on_page, reacted, Reacted};
use super::super::store::reaction_name;
use crate::db;

fn item(channel: &str, ts: &str, reactions: Value) -> Value {
    json!({ "type": "message", "channel": channel, "message": { "ts": ts, "user": "U2", "text": "PTAL", "permalink": "", "reactions": reactions } })
}

fn page(items: Value) -> Value {
    json!({ "ok": true, "items": items, "response_metadata": { "next_cursor": "" } })
}

fn ts(found: &[Reacted]) -> Vec<&str> {
    found.iter().map(|r| r.ts.as_str()).collect()
}

#[test]
fn only_messages_i_reacted_to_with_the_emoji_count_each_once() {
    let v = page(json!([
        item("C1", "1.1", json!([{ "name": "reindeer-harness", "users": ["U1"], "count": 1 }])),
        item("C1", "1.2", json!([{ "name": "reindeer-harness", "users": ["U2"], "count": 1 }])),
        item("C1", "1.3", json!([{ "name": "eyes", "users": ["U1"], "count": 1 }])),
        item("C1", "1.4", json!([{ "name": "eyes", "users": ["U1"] }, { "name": "reindeer-harness", "users": ["U3", "U1"] }])),
        { "type": "file", "file": { "reactions": [{ "name": "reindeer-harness", "users": ["U1"] }] } },
        item("", "1.5", json!([{ "name": "reindeer-harness", "users": ["U1"] }])),
        item("C1", "1.1", json!([{ "name": "reindeer-harness", "users": ["U1"] }])),
    ]));
    assert_eq!(ts(&reacted(&v, "U1", "reindeer-harness")), ["1.1", "1.4"]);
}

#[test]
fn a_handled_reaction_is_skipped() {
    let c = db::open(":memory:").unwrap();
    db::mark_slack_reaction_handled(&c, "C1", "1.1").unwrap();
    let mine = json!([{ "name": "reindeer-harness", "users": ["U1"] }]);
    let v = page(json!([
        item("C1", "1.1", mine.clone()),
        item("C1", "1.2", mine.clone()),
        item("C2", "1.1", mine)
    ]));
    let mut is_new =
        |r: &Reacted| db::slack_reaction_handled(&c, &r.channel, &r.ts).map(|handled| !handled);
    let found = new_on_page(&v, "U1", "reindeer-harness", &mut is_new).unwrap();
    assert_eq!(
        found
            .iter()
            .map(|r| (r.channel.as_str(), r.ts.as_str()))
            .collect::<Vec<_>>(),
        [("C1", "1.2"), ("C2", "1.1")]
    );
}

#[test]
fn a_reacted_reply_goes_to_its_thread_and_a_dm_is_named_after_the_person() {
    let reply = Reacted {
        channel: "C1".into(),
        ts: "2.2".into(),
        message: json!({ "ts": "2.2", "thread_ts": "2.1", "user": "U2", "text": "hi", "permalink": "https://a.slack.com/archives/C1/p22" }),
    };
    let h = as_hit(
        &reply,
        &json!({ "id": "C1", "name": "ops" }),
        &mut |u: &str| u.to_string(),
    )
    .unwrap();
    assert_eq!(
        (
            h.channel.as_str(),
            h.channel_name.as_str(),
            h.thread_ts.as_str(),
            h.in_thread,
            h.direct
        ),
        ("C1", "#ops", "2.1", true, false)
    );
    let dm = Reacted {
        channel: "D1".into(),
        ts: "3.1".into(),
        message: json!({ "ts": "3.1", "user": "U2", "text": "hey", "permalink": "" }),
    };
    let h = as_hit(
        &dm,
        &json!({ "is_im": true, "user": "U2" }),
        &mut |_: &str| "ann".into(),
    )
    .unwrap();
    assert_eq!(
        (
            h.channel.as_str(),
            h.channel_name.as_str(),
            h.thread_ts.as_str(),
            h.in_thread,
            h.direct
        ),
        ("D1", "ann", "3.1", false, true)
    );
}

#[test]
fn the_emoji_is_kept_without_colons_and_a_blank_one_is_the_default() {
    assert_eq!(reaction_name(" :eyes: "), "eyes");
    assert_eq!(reaction_name("reindeer-harness"), "reindeer-harness");
    assert_eq!(reaction_name("::"), "reindeer-harness");
    assert_eq!(reaction_name(""), "reindeer-harness");
}

#[test]
fn the_emoji_starts_as_reindeer_harness_and_keeps_what_is_saved() {
    let c = db::open(":memory:").unwrap();
    assert_eq!(
        super::super::status(&c).unwrap().reaction,
        "reindeer-harness"
    );
    assert_eq!(super::super::set_reaction(&c, ":eyes:").unwrap(), "eyes");
    assert_eq!(super::super::status(&c).unwrap().reaction, "eyes");
}
