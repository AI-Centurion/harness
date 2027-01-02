use serde_json::json;

use crate::protocol::{Command, Conversation, Event, Message, Person, ReadUpTo};

#[test]
fn a_state_leaves_out_empty_fields() {
    assert_eq!(serde_json::to_value(Event::state("connecting", "")).unwrap(), json!({ "type": "state", "state": "connecting" }));
}

/// Field for field what `src-tauri/src/inbox/store.rs` reads into its `Update`.
#[test]
fn an_update_has_the_fields_harness_reads() {
    let message = Message { conversation: "c".into(), id: "i".into(), sender: "s".into(), kind: "text".into(), sent_at: 5, ..Message::default() };
    let update = Event {
        people: vec![Person { address: "s".into(), name: "+1".into(), placeholder: true }],
        conversations: vec![Conversation { address: "c".into(), name: String::new(), group: false }],
        messages: vec![message],
        history: true,
        read_up_to: vec![ReadUpTo { conversation: "c".into(), at: 7 }],
        ..Event::update()
    };
    let expected = json!({
        "type": "update",
        "people": [{ "address": "s", "name": "+1", "placeholder": true }],
        "conversations": [{ "address": "c", "name": "", "group": false }],
        "messages": [{ "conversation": "c", "id": "i", "sender": "s", "from_me": false, "read": false, "kind": "text", "text": "",
            "file_name": "", "mime": "", "sent_at": 5, "service_data": "" }],
        "history": true,
        "read_up_to": [{ "conversation": "c", "at": 7 }],
    });
    assert_eq!(serde_json::to_value(update).unwrap(), expected);
}

#[test]
fn an_empty_update_is_not_sent() {
    assert!(Event::update().is_empty_update());
}

#[test]
fn reads_the_commands_harness_sends() {
    let read: Command = serde_json::from_str(r#"{"type":"read","request":3,"conversation":"c","messages":[{"id":"i","service_data":"{}"}]}"#).unwrap();
    assert_eq!((read.kind.as_str(), read.request, read.messages[0].id.as_str()), ("read", 3, "i"));
    let download: Command = serde_json::from_str(r#"{"type":"download","request":4,"conversation":"c","message_id":"m","service_data":"d"}"#).unwrap();
    assert_eq!((download.message_id.as_str(), download.service_data.as_str()), ("m", "d"));
}
