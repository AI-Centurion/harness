//! What WhatsApp sends once connected, on a client that never connects.

use std::io::Write;

use flate2::write::ZlibEncoder;
use whatsapp_rust::types::events::LazyHistorySync;
use whatsapp_rust::waproto::prelude::ProtoMessage;
use whatsapp_rust::waproto::whatsapp as wa;

use super::support::{helper, offline_client};
use crate::events::{emit_names, on_history};

fn packed(history: &wa::HistorySync) -> LazyHistorySync {
    packed_bytes(history.encode_to_vec())
}

fn packed_bytes(bytes: Vec<u8>) -> LazyHistorySync {
    let mut zlib = ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    zlib.write_all(&bytes).unwrap();
    LazyHistorySync::new(zlib.finish().unwrap().into(), bytes.len(), 0, None, None)
}

#[tokio::test]
async fn older_chats_come_one_update_each_and_then_the_chosen_names() {
    let (helper, written) = helper("on-history");
    let client = offline_client(&helper.folder).await;
    let mut history = wa::HistorySync::default();
    for id in ["1@g.us", "2@g.us"] {
        let mut chat = wa::Conversation::default();
        chat.id = id.into();
        chat.name = Some("Team".into());
        history.conversations.push(chat);
    }
    let mut chosen = wa::Pushname::default();
    chosen.id = Some("111@s.whatsapp.net".into());
    chosen.pushname = Some("Annie".into());
    history.pushnames.push(chosen);
    on_history(&helper, &client, &packed(&history)).await;
    let events = written.events();
    assert_eq!(events.len(), 3);
    assert!(events[..2].iter().all(|e| e["history"] == true));
    assert_eq!(events[2]["people"][0]["name"], "Annie");
}

#[tokio::test]
async fn unreadable_older_chats_are_left_out() {
    let (helper, written) = helper("on-history-broken");
    let client = offline_client(&helper.folder).await;
    on_history(&helper, &client, &LazyHistorySync::new(vec![1, 2, 3].into(), 3, 0, None, None)).await;
    assert!(written.events().is_empty());
}

#[tokio::test]
async fn the_names_go_out_even_when_the_groups_cannot_be_listed() {
    let (helper, written) = helper("emit-names");
    let client = offline_client(&helper.folder).await;
    helper.names.save(&whatsapp_rust::Jid::pn("111"), "Ann");
    emit_names(&helper, &client).await;
    let events = written.events();
    assert_eq!(events[0]["people"][0]["name"], "Ann");
    assert!(events[0].get("conversations").is_none());
}

#[tokio::test]
async fn chosen_names_that_cannot_be_read_are_left_out() {
    let (helper, written) = helper("on-history-broken-names");
    let client = offline_client(&helper.folder).await;
    let mut history = wa::HistorySync::default();
    let mut chat = wa::Conversation::default();
    chat.id = "1@g.us".into();
    chat.name = Some("Team".into());
    history.conversations.push(chat);
    let mut bytes = history.encode_to_vec();
    // One chosen name, two bytes long, that are not a chosen name.
    bytes.extend([0x3a, 0x02, 0xff, 0xff]);
    on_history(&helper, &client, &packed_bytes(bytes)).await;
    assert_eq!(written.events().len(), 1);
}

#[test]
fn a_group_named_is_one_conversation() {
    let update = crate::events::group_named(&whatsapp_rust::Jid::group("1"), "Team");
    assert_eq!(serde_json::to_value(update).unwrap(), serde_json::json!({ "type": "update", "conversations": [{ "address": "1@g.us", "name": "Team", "group": true }] }));
}
