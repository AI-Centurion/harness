//! What Harness is told about messages, reads and names, on a client that never connects.

use std::sync::Arc;

use serde_json::{Value, json};
use whatsapp_rust::types::events::{BatchOrigin, ContactUpdate, Event, GroupUpdate, InboundMessage, MessageBatch, Receipt};
use whatsapp_rust::types::message::{MessageInfo, MessageSource};
use whatsapp_rust::wacore::stanza::groups::GroupNotificationAction;
use whatsapp_rust::wacore::types::presence::ReceiptType;
use whatsapp_rust::waproto::whatsapp as wa;
use whatsapp_rust::{Jid, Timestamp};

use super::support::{helper, offline_client};
use crate::events::on_message_event;

/// What the helper writes when WhatsApp sends `event`.
async fn told(test: &str, event: Event) -> Vec<Value> {
    let (helper, written) = helper(test);
    let client = offline_client(&helper.folder).await;
    on_message_event(&helper, &client, &event).await;
    written.events()
}

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_secs(seconds).unwrap()
}

fn from_ann(is_from_me: bool) -> MessageSource {
    MessageSource { chat: Jid::pn("111"), sender: Jid::pn("111"), is_from_me, ..MessageSource::default() }
}

#[tokio::test]
async fn a_new_message_comes_with_its_chat() {
    let mut text = wa::Message::default();
    text.conversation = Some("hi".into());
    let info = MessageInfo { source: from_ann(false), id: "M1".into(), timestamp: at(5), push_name: "Ann".into(), ..MessageInfo::default() };
    let message = InboundMessage::builder().message(Arc::new(text)).info(Arc::new(info)).build();
    let batch = MessageBatch::builder().messages(vec![message].into()).origin(BatchOrigin::Live).build();
    let told = told("new-message", Event::Messages(batch)).await;
    let message = &told[0]["messages"][0];
    assert_eq!((&message["conversation"], &message["text"], &message["sent_at"]), (&json!("111@s.whatsapp.net"), &json!("hi"), &json!(5)));
}

#[tokio::test]
async fn only_what_the_user_read_elsewhere_is_marked_read() {
    let receipt = |is_from_me, kind| Event::Receipt(Receipt::builder().source(from_ann(is_from_me)).message_ids(vec![]).timestamp(at(5)).r#type(kind).offline(false).build());
    let read = [json!({ "type": "update", "read_up_to": [{ "conversation": "111@s.whatsapp.net", "at": 5 }] })];
    assert_eq!(told("read-self", receipt(false, ReceiptType::ReadSelf)).await, read);
    assert_eq!(told("read-by-me", receipt(true, ReceiptType::Read)).await, read);
    assert!(told("read-by-them", receipt(false, ReceiptType::Read)).await.is_empty());
}

#[tokio::test]
async fn a_saved_contact_gets_its_name() {
    let mut action = wa::sync_action_value::ContactAction::default();
    action.first_name = Some("Ann".into());
    let contact = ContactUpdate::builder().jid(Jid::pn("111")).timestamp(at(5)).action(Box::new(action)).from_full_sync(false).build();
    let told = told("contact", Event::ContactUpdate(contact)).await;
    assert_eq!(told[0]["people"][0]["name"], "Ann");
}

#[tokio::test]
async fn a_renamed_group_gets_its_name_and_other_group_changes_say_nothing() {
    let change = |action| Event::GroupUpdate(GroupUpdate::builder().group_jid(Jid::group("1")).timestamp(at(5)).is_lid_addressing_mode(false).action(Box::new(action)).build());
    let renamed = told("renamed", change(GroupNotificationAction::subject().subject("Team".into()).build())).await;
    assert_eq!(renamed[0]["conversations"], json!([{ "address": "1@g.us", "name": "Team", "group": true }]));
    // The group's name has to be asked for, which needs a connection.
    assert!(told("added", change(GroupNotificationAction::add().participants(vec![]).build())).await.is_empty());
    assert!(told("other", change(GroupNotificationAction::unknown().tag("new".into()).build())).await.is_empty());
}
