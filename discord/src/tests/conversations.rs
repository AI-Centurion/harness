//! New messages, mentions, older messages at a start, replies, reads, files and mutes.

use serde_json::{json, Value};

use super::fake_discord::{FakeDiscord, GatewayConnection};
use super::made_up::*;
use super::support::{saved_session, RunningHelper};

/// A helper started with the saved sign-in, past READY.
fn connected(fake: &FakeDiscord, name: &str) -> (RunningHelper, GatewayConnection) {
    let helper = RunningHelper::start(fake, name, false, Some(saved_session()));
    let mut gateway = fake.next_connection();
    assert_eq!(gateway.opening["op"], 2);
    gateway.dispatch("READY", ready());
    helper.wait_for(|e| e["state"] == "connected");
    (helper, gateway)
}

#[test]
fn direct_and_group_messages_open_tabs_and_server_messages_only_when_they_mention_the_user() {
    let fake = FakeDiscord::start();
    fake.answer("GET", &format!("/channels/{GENERAL}/messages?before={}&limit=10", message_id(32)), 200, json!([message(31, GENERAL, jonas(), "Who is bringing the cake?")]));
    let (helper, mut gateway) = connected(&fake, "tabs");

    gateway.dispatch("MESSAGE_CREATE", message(30, DIRECT, lena(), "See you at 8"));
    let (update, direct) = helper.message(&message_id(30));
    assert_eq!((direct["opens_tab"].clone(), update["history"].clone()), (json!(true), Value::Null));

    gateway.dispatch("MESSAGE_CREATE", message(33, GROUP, jonas(), "Keys are under the mat"));
    let (update, group) = helper.message(&message_id(33));
    assert_eq!(group["opens_tab"], true);
    assert_eq!(update["conversations"][0]["name"], "Harbour Street");
    assert!(update["people"].as_array().unwrap().contains(&json!({ "address": JONAS, "name": "jonasw", "placeholder": false })));

    gateway.dispatch("MESSAGE_CREATE", message(31, GENERAL, jonas(), "Who is bringing the cake?"));
    let (update, plain) = helper.message(&message_id(31));
    assert_eq!(plain["opens_tab"], false);
    assert_eq!(update["conversations"][0], json!({ "address": GENERAL, "name": "#general · Tea Club", "group": true, "muted": false }));

    let mut mention = message(32, GENERAL, lena(), "<@100> can you? <@&5100> too");
    mention["mentions"] = json!([me()]);
    gateway.dispatch("MESSAGE_CREATE", mention);
    let (_, mention) = helper.message(&message_id(32));
    assert_eq!(mention["opens_tab"], true);
    assert_eq!(mention["text"], "@Will Carter can you? @Organisers too");
    let before = helper.wait_for(|e| e["history"] == true && e["messages"][0]["id"] == message_id(31));
    assert_eq!(before["messages"].as_array().unwrap().len(), 1);

    let mut role = message(34, GENERAL, lena(), "<@&5100> meeting at 6");
    role["mention_roles"] = json!([ORGANISERS]);
    gateway.dispatch("MESSAGE_CREATE", role);
    assert_eq!(helper.message(&message_id(34)).1["opens_tab"], true);

    let mut everyone = message(35, GENERAL, lena(), "@everyone hello");
    everyone["mention_everyone"] = json!(true);
    gateway.dispatch("MESSAGE_CREATE", everyone);
    assert_eq!(helper.message(&message_id(35)).1["opens_tab"], false, "@everyone does not count, as in Slack");
    helper.close().unwrap();
}

#[test]
fn what_came_while_harness_was_off_is_fetched_where_the_user_has_not_read_or_was_mentioned() {
    let fake = FakeDiscord::start();
    fake.answer("GET", &format!("/channels/{DIRECT}/messages?after={}&limit=50", message_id(5)), 200, json!([message(10, DIRECT, lena(), "Are you coming tonight?")]));
    fake.answer("GET", &format!("/channels/{GENERAL}/messages?after={}&limit=50", message_id(15)), 200, json!([]));
    let (helper, _gateway) = connected(&fake, "catch-up");
    let (update, missed) = helper.message(&message_id(10));
    assert_eq!(update["history"], Value::Null, "a message that came while Harness was off is new to the user");
    assert_eq!(missed["read"], false);
    helper.wait_for(|_| fake.was_asked(&format!("GET /channels/{GENERAL}/messages?after=")));
    assert!(!fake.was_asked(&format!("GET /channels/{GROUP}/")), "the group is read");
    assert!(!fake.was_asked(&format!("GET /channels/{ANNOUNCEMENTS}/")), "no mention there");
    helper.close().unwrap();
}

#[test]
fn a_reply_is_sent_once_and_the_gateways_copy_has_the_same_id() {
    let fake = FakeDiscord::start();
    fake.answer("POST", &format!("/channels/{DIRECT}/messages"), 200, json!({ "id": message_id(40), "channel_id": DIRECT }));
    let (mut helper, mut gateway) = connected(&fake, "reply");
    let answer = helper.ask(json!({ "type": "send", "conversation": DIRECT, "text": "On my way" }));
    assert_eq!(answer.get("error"), None);
    let sent: Vec<_> = fake.asked().into_iter().filter(|a| a.method == "POST").collect();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].body["content"], "On my way");
    assert!(sent[0].body["nonce"].as_str().is_some_and(|n| !n.is_empty()));
    let (_, own) = helper.message(&message_id(40));
    assert_eq!((own["from_me"].clone(), own["sender"].clone()), (json!(true), json!(ME)));

    gateway.dispatch("MESSAGE_CREATE", message(40, DIRECT, me(), "On my way"));
    let echo = helper.wait_for(|e| e["conversations"].is_array() && e["messages"][0]["id"] == message_id(40));
    // Harness keeps one message for each ID in a conversation, so the echo adds nothing.
    assert_eq!((echo["messages"][0]["from_me"].clone(), echo["messages"].as_array().unwrap().len()), (json!(true), 1));

    let long = helper.ask(json!({ "type": "send", "conversation": DIRECT, "text": "a".repeat(2001) }));
    assert!(long["error"].as_str().unwrap().contains("2,000"));
    helper.close().unwrap();
}

#[test]
fn reading_in_harness_marks_the_newest_message_read_in_discord() {
    let fake = FakeDiscord::start();
    fake.answer("POST", &format!("/channels/{DIRECT}/messages/{}/ack", message_id(10)), 200, json!({ "token": null }));
    let (mut helper, _gateway) = connected(&fake, "read");
    let messages = json!([{ "id": message_id(9) }, { "id": format!("{}.1", message_id(10)) }]);
    let answer = helper.ask(json!({ "type": "read", "conversation": DIRECT, "messages": messages }));
    assert_eq!(answer.get("error"), None);
    assert!(fake.was_asked(&format!("POST /channels/{DIRECT}/messages/{}/ack", message_id(10))));
    helper.close().unwrap();
}

#[test]
fn each_attachment_is_a_message_and_its_file_is_downloaded_from_a_fresh_address() {
    let fake = FakeDiscord::start();
    let files = format!("{}kitchen.jpg", fake.endpoints.file_servers[0]);
    let mut with_files = message(50, GROUP, lena(), "The kitchen wall is down");
    with_files["attachments"] = json!([
        { "id": "1", "filename": "kitchen.jpg", "content_type": "image/jpeg", "url": files },
        { "id": "2", "filename": "quote.pdf", "content_type": "application/pdf", "url": "https://elsewhere.example/quote.pdf" },
    ]);
    fake.answer("GET", &format!("/channels/{GROUP}/messages?around={}&limit=1", message_id(50)), 200, json!([with_files.clone()]));
    let (mut helper, mut gateway) = connected(&fake, "files");
    gateway.dispatch("MESSAGE_CREATE", with_files);
    let (_, photo) = helper.message(&message_id(50));
    assert_eq!((photo["kind"].clone(), photo["text"].clone(), photo["service_data"].clone()), (json!("image"), json!("The kitchen wall is down"), json!("0")));
    let (_, pdf) = helper.message(&format!("{}.1", message_id(50)));
    assert_eq!((pdf["kind"].clone(), pdf["file_name"].clone(), pdf["text"].clone()), (json!("document"), json!("quote.pdf"), json!("")));

    let answer = helper.ask(json!({ "type": "download", "conversation": GROUP, "message_id": message_id(50), "service_data": "0" }));
    let file = answer["file"].as_str().unwrap();
    assert_eq!(std::fs::read_to_string(file).unwrap(), "made-up file kitchen.jpg");
    let elsewhere = helper.ask(json!({ "type": "download", "conversation": GROUP, "message_id": format!("{}.1", message_id(50)), "service_data": "1" }));
    assert_eq!(elsewhere["error"], "This file is not on Discord's file servers.");
    helper.close().unwrap();
}

#[test]
fn discords_mutes_come_with_new_conversations_and_with_each_change() {
    let fake = FakeDiscord::start();
    let (helper, mut gateway) = connected(&fake, "mutes");
    gateway.dispatch("MESSAGE_CREATE", message(60, ANNOUNCEMENTS, lena(), "New opening hours"));
    let (update, _) = helper.message(&message_id(60));
    assert_eq!(update["conversations"][0]["muted"], true);

    gateway.dispatch("USER_GUILD_SETTINGS_UPDATE", json!({ "guild_id": SERVER, "muted": true, "mute_config": null, "channel_overrides": [] }));
    let mutes = helper.wait_for(|e| e["mutes"].is_array());
    let mut muted: Vec<_> = mutes["mutes"].as_array().unwrap().iter().filter(|m| m["muted"] == true).map(|m| m["conversation"].as_str().unwrap().to_string()).collect();
    muted.sort();
    assert_eq!(muted, ["5001", "5002", "5010"]);

    gateway.dispatch("USER_GUILD_SETTINGS_UPDATE", json!({ "guild_id": null, "muted": false, "channel_overrides": [{ "channel_id": DIRECT, "muted": true, "mute_config": { "end_time": "2999-01-01T00:00:00+00:00" } }] }));
    let private = helper.wait_for(|e| e["mutes"].as_array().is_some_and(|m| m.iter().any(|m| m["conversation"] == DIRECT)));
    let direct = private["mutes"].as_array().unwrap().iter().find(|m| m["conversation"] == DIRECT).unwrap().clone();
    assert_eq!(direct["muted"], true);
    helper.close().unwrap();
}

#[test]
fn edits_and_deletions_of_seen_messages_reach_harness() {
    let fake = FakeDiscord::start();
    let (helper, mut gateway) = connected(&fake, "edits");
    gateway.dispatch("MESSAGE_CREATE", message(70, DIRECT, lena(), "See you at 8"));
    helper.message(&message_id(70));
    gateway.dispatch("MESSAGE_UPDATE", message(70, DIRECT, lena(), "See you at 9"));
    let edit = helper.wait_for(|e| e["edits"].is_array());
    assert_eq!(edit["edits"][0]["text"], "See you at 9");
    gateway.dispatch("MESSAGE_DELETE", json!({ "id": message_id(70), "channel_id": DIRECT }));
    let deleted = helper.wait_for(|e| e["edits"][0]["deleted"] == true);
    assert_eq!(deleted["edits"][0]["sender"], LENA);
    helper.close().unwrap();
}
