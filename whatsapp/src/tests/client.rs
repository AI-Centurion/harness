//! The parts that need a client, on one that never connects.

use serde_json::json;
use whatsapp_rust::wacore::types::lid_pn::LearningSource;
use whatsapp_rust::wacore::types::message::{EditAttribute, MessageInfo};
use whatsapp_rust::waproto::prelude::MessageField;
use whatsapp_rust::waproto::whatsapp as wa;
use whatsapp_rust::Jid;

use super::support::{folder, helper, offline_client};
use crate::incoming::{add, Incoming};
use crate::names::address;
use crate::protocol::{Edit, Event};

fn text(text: &str) -> wa::Message {
    let mut m = wa::Message::default();
    m.conversation = Some(text.into());
    m
}

fn incoming<'a>(chat: Jid, sender: Jid, from_me: bool, message: &'a wa::Message) -> Incoming<'a> {
    Incoming { chat, sender, from_me, id: "M1".into(), chosen_name: "Annie".into(), sent_at: 9, message, is_edit: false }
}

#[tokio::test]
async fn a_hidden_id_becomes_the_phone_number_once_known() {
    let client = offline_client(&folder("address")).await;
    assert_eq!(address(&client, &Jid::lid("555")).await, Jid::lid("555"));
    assert_eq!(address(&client, &Jid::pn_device("111", 3)).await, Jid::pn("111"));
    client.add_lid_pn_mapping("555", "447700900123", LearningSource::Usync).await.unwrap();
    assert_eq!(address(&client, &Jid::lid_device("555", 2)).await, Jid::pn("447700900123"));
}

#[tokio::test]
async fn a_message_from_a_person_names_the_chat_after_them() {
    let (helper, _) = helper("add-person");
    let client = offline_client(&helper.folder).await;
    let (ann, message) = (Jid::pn("111"), text("hi"));
    let mut update = Event::update();
    add(&mut update, &client, &helper.names, incoming(ann.clone(), ann.clone(), false, &message), false).await;
    let expected = json!({
        "type": "update",
        "people": [{ "address": "111@s.whatsapp.net", "name": "Annie", "placeholder": false }],
        "conversations": [{ "address": "111@s.whatsapp.net", "name": "", "group": false }],
        "messages": [{ "conversation": "111@s.whatsapp.net", "id": "M1", "sender": "111@s.whatsapp.net", "from_me": false, "read": false,
            "kind": "text", "text": "hi", "file_name": "", "mime": "", "sent_at": 9,
            "service_data": r#"{"chat":"111@s.whatsapp.net","sender":"111@s.whatsapp.net"}"# }],
    });
    assert_eq!(serde_json::to_value(update).unwrap(), expected);
}

#[tokio::test]
async fn my_own_message_is_read_and_does_not_take_my_name_for_theirs() {
    let (helper, _) = helper("add-mine");
    let client = offline_client(&helper.folder).await;
    let message = text("hello");
    let mut update = Event::update();
    add(&mut update, &client, &helper.names, incoming(Jid::pn("111"), Jid::pn("999"), true, &message), false).await;
    assert!(update.messages[0].read && update.messages[0].from_me);
    assert!(update.people[0].placeholder);
}

#[tokio::test]
async fn in_a_group_the_sender_is_named_and_not_the_group() {
    let (helper, _) = helper("add-group");
    let client = offline_client(&helper.folder).await;
    let (group, message) = (Jid::group("120363"), text("all"));
    let mut update = Event::update();
    add(&mut update, &client, &helper.names, incoming(group.clone(), Jid::pn("222"), false, &message), true).await;
    assert_eq!((update.people[0].address.as_str(), update.people[0].name.as_str()), ("222@s.whatsapp.net", "Annie"));
    assert!(update.conversations[0].group && update.messages[0].read);
    let mut mine = Event::update();
    add(&mut mine, &client, &helper.names, incoming(group, Jid::pn("999"), true, &message), false).await;
    assert!(mine.people.is_empty() && mine.messages.len() == 1);
}

#[tokio::test]
async fn edits_deletions_and_messages_without_content_or_from_channels() {
    let (helper, _) = helper("add-edits");
    let client = offline_client(&helper.folder).await;
    let ann = Jid::pn("111");
    let mut update = Event::update();
    let edited = text("fixed");
    add(&mut update, &client, &helper.names, Incoming { is_edit: true, ..incoming(ann.clone(), ann.clone(), false, &edited) }, false).await;
    let mut revoke = wa::message::ProtocolMessage::default();
    revoke.r#type = Some(wa::message::protocol_message::Type::REVOKE);
    let mut deletion = wa::Message::default();
    deletion.protocol_message = MessageField::some(revoke);
    add(&mut update, &client, &helper.names, incoming(ann.clone(), ann.clone(), true, &deletion), false).await;
    let nothing = wa::Message::default();
    add(&mut update, &client, &helper.names, incoming(ann.clone(), ann.clone(), false, &nothing), false).await;
    add(&mut update, &client, &helper.names, incoming(Jid::status_broadcast(), ann.clone(), false, &edited), false).await;
    let address = "111@s.whatsapp.net".to_string();
    assert_eq!(update.edits, [
        Edit { conversation: address.clone(), id: "M1".into(), sender: address.clone(), from_me: false, text: "fixed".into(), deleted: false },
        Edit { conversation: address.clone(), id: String::new(), sender: address, from_me: true, text: String::new(), deleted: true },
    ]);
    assert!(update.messages.is_empty() && update.people.is_empty());
}

#[test]
fn a_live_message_keeps_what_whatsapp_said_about_it() {
    let mut info = MessageInfo::default();
    info.source.chat = Jid::group("120363");
    info.source.sender = Jid::pn_device("222", 4);
    info.source.is_from_me = true;
    info.id = "ABC".into();
    info.push_name = "Bo".into();
    info.timestamp = whatsapp_rust::Timestamp::from_secs(1_700_000_000).unwrap();
    info.edit = EditAttribute::MessageEdit;
    let message = text("x");
    let live = Incoming::live(&info, &message);
    assert_eq!((live.chat, live.sender, live.id.as_str(), live.chosen_name.as_str(), live.sent_at), (Jid::group("120363"), Jid::pn_device("222", 4), "ABC", "Bo", 1_700_000_000));
    assert!(live.from_me && live.is_edit && live.message.conversation.as_deref() == Some("x"));
    info.edit = EditAttribute::AdminEdit;
    assert!(Incoming::live(&info, &message).is_edit);
    info.edit = EditAttribute::SenderRevoke;
    assert!(!Incoming::live(&info, &message).is_edit);
}
