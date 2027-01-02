//! Conversations and messages against the stand-in's made-up inbox (PROTOCOL.md sections 10, 11, 13 and 14).

use std::sync::Arc;

use serde_json::{Value, json};

use super::harness_side::{RunningHelper, TestFolder, linked_helper, wait_until};
use super::stand_in::StandInGoogle;
use super::stand_in::phone::SendBehaviour;
use super::stand_in::records::{START_MICROS, made_up_inbox, text_message};
use crate::wire::{FieldValue, Fields, Message};

fn linked_with_inbox(google: &Arc<StandInGoogle>, folder: &TestFolder) -> RunningHelper {
    made_up_inbox(&mut google.phone());
    let helper = linked_helper(google, folder);
    helper.wait_for("the stranger's history", |e| has_message(e, "m-code"));
    helper.wait_for("Alice's history", |e| has_message(e, "m-hello"));
    helper
}

fn has_message(event: &Value, id: &str) -> bool {
    event["type"] == "update"
        && event["messages"]
            .as_array()
            .is_some_and(|m| m.iter().any(|m| m["id"] == id))
}

fn message(helper: &RunningHelper, id: &str) -> Value {
    let update = helper.wait_for(&format!("message {id}"), |e| has_message(e, id));
    update["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == id)
        .unwrap()
        .clone()
}

fn record_update(record: Message) -> Message {
    Message::new(3).message(
        3,
        Message::new(2).with(2, FieldValue::List(vec![FieldValue::Message(record)])),
    )
}

#[test]
fn the_listing_gives_people_numbers_conversations_and_their_older_messages() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let helper = linked_with_inbox(&google, &folder);
    let listing = helper.wait_for("the conversations", |e| e["conversations"].is_array());
    let people = listing["people"].as_array().unwrap();
    assert!(people.contains(
        &json!({"address": "participant:p-alice", "name": "Alice Example", "placeholder": false})
    ));
    assert!(people.contains(
        &json!({"address": "participant:p-stranger", "name": "+15550102", "placeholder": true})
    ));
    assert!(
        listing["phone_numbers"]
            .as_array()
            .unwrap()
            .contains(&json!({"address": "participant:p-alice", "number": "+15550101"}))
    );
    assert!(listing["conversations"].as_array().unwrap().contains(
        &json!({"address": "conversation:c-alice", "name": "Alice Example", "group": false})
    ));
    assert_eq!(
        listing["read_up_to"],
        json!([{"conversation": "conversation:c-stranger", "at": START_MICROS / 1_000_000}])
    );
    let history = helper.wait_for("Alice's history", |e| has_message(e, "m-hello"));
    assert_eq!(history["history"], true);
    let question = message(&helper, "m-question");
    assert_eq!(
        (
            question["sender"].as_str(),
            question["text"].as_str(),
            question["read"].as_bool()
        ),
        (
            Some("participant:p-alice"),
            Some("Are you coming?"),
            Some(false)
        )
    );
    let hello = message(&helper, "m-hello");
    assert_eq!(
        (hello["sender"].as_str(), hello["from_me"].as_bool()),
        (Some("user"), Some(true))
    );
    let photo = message(&helper, "m-photo");
    assert_eq!(
        (photo["kind"].as_str(), photo["mime"].as_str()),
        (Some("image"), Some("image/jpeg"))
    );
    assert!(!photo["file_name"].as_str().unwrap().contains('/'));
    helper.stop().unwrap();
}

#[test]
fn a_new_message_from_the_phone_reaches_harness() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let helper = linked_with_inbox(&google, &folder);
    google.push_update(record_update(text_message(
        "m-new",
        "c-alice",
        "p-alice",
        "On my way",
        START_MICROS + 600_000_000,
        100,
    )));
    let new = message(&helper, "m-new");
    assert_eq!(
        (new["text"].as_str(), new["read"].as_bool()),
        (Some("On my way"), Some(false))
    );
    assert_ne!(
        helper.wait_for("the new message", |e| has_message(e, "m-new"))["history"],
        true
    );
    helper.stop().unwrap();
}

#[test]
fn a_sent_text_reaches_harness_before_its_answer() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let mut helper = linked_with_inbox(&google, &folder);
    let answer = helper.ask(
        json!({"type": "send", "conversation": "conversation:c-alice", "text": "See you soon"}),
    );
    assert_eq!(answer.get("error"), None, "{answer}");
    let events = helper.events();
    let sent = events
        .iter()
        .position(|e| has_message(e, "sent-1"))
        .expect("the sent message");
    let answered = events
        .iter()
        .position(|e| e["type"] == "answer" && e["request"] == answer["request"])
        .unwrap();
    assert!(sent < answered);
    let shown = message(&helper, "sent-1");
    assert_eq!(
        (shown["text"].as_str(), shown["from_me"].as_bool()),
        (Some("See you soon"), Some(true))
    );
    let body = google.phone().sent[0].clone();
    assert_eq!(body.text(2), "c-alice");
    assert_eq!(
        body.message(3).messages(10)[0].message(2).text(1),
        "See you soon"
    );
    helper.stop().unwrap();
}

#[test]
fn a_send_that_fails_after_the_wait_becomes_an_edit() {
    let google = Arc::new(StandInGoogle::new());
    google.phone().send_behaviour = SendBehaviour::ConfirmNothing;
    let folder = TestFolder::new();
    let mut helper = linked_with_inbox(&google, &folder);
    let answer = helper.ask(
        json!({"type": "send", "conversation": "conversation:c-alice", "text": "Running late"}),
    );
    assert_eq!(answer.get("error"), None, "{answer}");
    let shown = helper.wait_for("the message shown while sending", |e| {
        e["messages"]
            .as_array()
            .is_some_and(|m| m.iter().any(|m| m["text"] == "Running late"))
    });
    let harness_id = shown["messages"][0]["id"].clone();
    let body: Fields = google.phone().sent[0].clone();
    let failed = google.phone().sent_record(&body, 8);
    google.push_update(record_update(failed));
    let edit = helper.wait_for("the failure edit", |e| e["edits"].is_array());
    assert_eq!(edit["edits"][0]["id"], harness_id);
    let text = edit["edits"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with("Running late\n\n") && text.contains("No service"),
        "{text}"
    );
    helper.stop().unwrap();
}

#[test]
fn sending_to_an_unknown_address_is_an_error() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let mut helper = linked_with_inbox(&google, &folder);
    let answer =
        helper.ask(json!({"type": "send", "conversation": "participant:p-alice", "text": "Hi"}));
    assert_eq!(
        answer["error"],
        "This is not a Google Messages conversation."
    );
    helper.stop().unwrap();
}

#[test]
fn marking_read_goes_up_to_the_newest_listed_message_in_any_order() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let mut helper = linked_with_inbox(&google, &folder);
    for order in [["m-question", "m-photo"], ["m-photo", "m-question"]] {
        let messages: Vec<Value> = order
            .iter()
            .map(|id| json!({"id": id, "service_data": ""}))
            .collect();
        let answer = helper.ask(
            json!({"type": "read", "conversation": "conversation:c-alice", "messages": messages}),
        );
        assert_eq!(answer.get("error"), None, "{answer}");
    }
    wait_until("both read marks", || google.phone().marked_read.len() == 2);
    let newest = ("c-alice".to_string(), "m-photo".to_string());
    assert_eq!(google.phone().marked_read, [newest.clone(), newest]);
    helper.stop().unwrap();
}
