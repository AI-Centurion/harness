use rusqlite::Connection;
use serde_json::json;

use super::*;

fn database() -> Connection {
    let c = crate::db::open(":memory:").unwrap();
    create_tables(&c).unwrap();
    c
}

/// Saves a message from Maria on WhatsApp and returns her conversation's id.
fn receive(c: &Connection, id: &str, sent_at: i64) -> i64 {
    let update = json!({
        "conversations": [{ "address": "maria", "name": "Maria", "group": false }],
        "messages": [{ "conversation": "maria", "id": id, "sender": "maria", "from_me": false, "read": false, "kind": "text", "text": id,
            "file_name": "", "mime": "", "sent_at": sent_at, "service_data": "" }],
    });
    save(c, "whatsapp", &serde_json::from_value(update).unwrap()).unwrap();
    conversations(c).unwrap()[0].id
}

fn unseen(c: &Connection, conversation: i64) -> Vec<String> {
    messages(c, conversation, 300).unwrap().into_iter().filter(|m| !m.seen_by_claude).map(|m| m.text).collect()
}

#[test]
fn a_conversation_keeps_its_projects_in_the_order_picked_until_its_service_is_disconnected() {
    let c = database();
    let id = receive(&c, "one", 1);
    assert!(conversation(&c, id).unwrap().projects.is_empty());
    set_projects(&c, id, &["web".into(), "api".into()]).unwrap();
    assert_eq!(conversation(&c, id).unwrap().projects, ["web", "api"]);
    set_projects(&c, id, &["api".into()]).unwrap();
    assert_eq!(conversation(&c, id).unwrap().projects, ["api"]);
    clear(&c, "whatsapp").unwrap();
    let kept: i64 = c.query_row("SELECT COUNT(*) FROM inbox_conversation_projects", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, 0);
}

#[test]
fn a_message_that_comes_in_while_claude_is_given_the_others_stays_unseen() {
    let c = database();
    let id = receive(&c, "one", 1);
    let given = messages(&c, id, 300).unwrap();
    receive(&c, "two", 2);
    mark_seen_by_claude(&c, id, &given).unwrap();
    assert_eq!(unseen(&c, id), ["two"]);
}

#[test]
fn a_newly_brought_in_claude_has_seen_nothing_and_one_that_ended_is_not_in_the_conversation() {
    let c = database();
    let id = receive(&c, "one", 1);
    mark_seen_by_claude(&c, id, &messages(&c, id, 300).unwrap()).unwrap();
    // No such queue item runs.
    set_agent(&c, id, 99).unwrap();
    assert_eq!(unseen(&c, id), ["one"]);
    assert_eq!(conversation(&c, id).unwrap().agent_item, None);
}

#[test]
fn the_tables_can_be_made_again_at_the_next_start() {
    let c = database();
    create_tables(&c).unwrap();
}

#[test]
fn a_conversation_with_one_person_knows_their_number_and_keeps_the_name_the_user_gave() {
    let c = database();
    let update = |address: &str, name: &str, group: bool| {
        json!({ "conversations": [{ "address": address, "name": name, "group": group }],
            "messages": [{ "conversation": address, "id": "1", "sender": format!("{address}-person"), "from_me": false, "read": false, "kind": "text",
                "text": "hi", "file_name": "", "mime": "", "sent_at": 1, "service_data": "" }] })
    };
    let number = |service: &str, u: serde_json::Value| {
        save(&c, service, &serde_json::from_value(u).unwrap()).unwrap();
        conversations(&c).unwrap().into_iter().find(|v| v.service == service).unwrap().number
    };
    assert_eq!(number("whatsapp", update("447700900123@s.whatsapp.net", "Maria", false)).as_deref(), Some("+447700900123"));
    assert_eq!(number("a", update("room", "Maria", false)), None);
    assert_eq!(number("b", update("room", "(555) 010-0199", false)).as_deref(), Some("(555) 010-0199"));
    assert_eq!(number("c", update("room", "5550100199", true)), None);
    assert_eq!(number("a", json!({ "phone_numbers": [{ "address": "room-person", "number": "+15550100" }] })).as_deref(), Some("+15550100"));

    let id = conversations(&c).unwrap().into_iter().find(|v| v.service == "a").unwrap().id;
    set_given_name(&c, id, "Jo").unwrap();
    save(&c, "a", &serde_json::from_value(update("room", "Maria", false)).unwrap()).unwrap();
    assert_eq!(conversation(&c, id).unwrap().name, "Jo");
}

#[test]
fn a_photo_takes_the_place_of_the_text_that_stood_for_it_while_the_phone_downloaded_it() {
    let c = database();
    let id = receive(&c, "one", 1);
    mark_seen_by_claude(&c, id, &messages(&c, id, 300).unwrap()).unwrap();
    let before = messages(&c, id, 300).unwrap().remove(0);
    let edit = json!({ "edits": [{ "conversation": "maria", "id": "one", "sender": "maria", "from_me": false, "text": "", "deleted": false,
        "media": { "kind": "image", "file_name": "IMG_0135.heic", "mime": "image/heic", "service_data": "address" } }] });
    save(&c, "whatsapp", &serde_json::from_value(edit).unwrap()).unwrap();
    let after = messages(&c, id, 300).unwrap().remove(0);
    assert_eq!((after.id, after.kind.as_str(), after.text.as_str(), after.edited), (before.id, "image", "", false));
    assert_eq!((after.file_name.as_str(), after.mime.as_str(), after.service_data.as_str()), ("IMG_0135.heic", "image/heic", "address"));
    assert_ne!(after.media_version, before.media_version);
    assert!(!after.seen_by_claude);
}

#[test]
fn an_edit_without_media_changes_the_text_of_its_senders_message_only() {
    let c = database();
    let id = receive(&c, "one", 1);
    for (sender, text) in [("tom", "not his"), ("maria", "changed")] {
        let edit = json!({ "edits": [{ "conversation": "maria", "id": "one", "sender": sender, "from_me": false, "text": text, "deleted": false }] });
        save(&c, "whatsapp", &serde_json::from_value(edit).unwrap()).unwrap();
        let m = messages(&c, id, 300).unwrap().remove(0);
        assert_eq!((m.text.as_str(), m.edited), if sender == "tom" { ("one", false) } else { ("changed", true) });
    }
}

#[test]
fn reading_a_conversation_gives_what_was_unread_once() {
    let c = database();
    let id = receive(&c, "one", 1);
    receive(&c, "two", 2);
    assert_eq!(conversation(&c, id).unwrap().unread, 2);
    let mut read_now: Vec<_> = read(&c, id).unwrap().into_iter().map(|m| m.text).collect();
    read_now.sort();
    assert_eq!(read_now, ["one", "two"]);
    assert_eq!(conversation(&c, id).unwrap().unread, 0);
    assert!(read(&c, id).unwrap().is_empty());
}

#[test]
fn muting_closes_the_tab_and_a_closed_tab_can_be_opened_again() {
    let c = database();
    let id = receive(&c, "one", 1);
    let is_open = |id| conversation(&c, id).unwrap().tab_opened_at.is_some();
    set_tab(&c, id, true).unwrap();
    assert!(is_open(id));
    set_muted(&c, id, true).unwrap();
    assert!(conversation(&c, id).unwrap().muted && !is_open(id));
    set_muted(&c, id, false).unwrap();
    set_tab(&c, id, true).unwrap();
    set_tab(&c, id, false).unwrap();
    assert!(!is_open(id));
}

#[test]
fn finds_a_message_and_a_conversation_by_address() {
    let c = database();
    let id = receive(&c, "one", 1);
    let newest = messages(&c, id, 1).unwrap().remove(0);
    assert_eq!(message(&c, newest.id).unwrap().text, "one");
    assert!(message(&c, newest.id + 1).is_err());
    assert!(has_conversation(&c, "whatsapp", "maria").unwrap());
    assert!(!has_conversation(&c, "instagram", "maria").unwrap());
}

#[test]
fn a_chat_the_service_mutes_starts_muted_and_later_mutes_keep_an_open_tab_open() {
    let c = database();
    let chat = |muted: bool| json!({
        "conversations": [{ "address": "family", "name": "Family", "group": true, "muted": muted }],
        "messages": [{ "conversation": "family", "id": "m1", "sender": "maria", "from_me": false, "read": false, "kind": "text", "text": "Hello",
            "file_name": "", "mime": "", "sent_at": 1, "service_data": "" }],
    });
    save(&c, "telegram", &serde_json::from_value(chat(true)).unwrap()).unwrap();
    let family = conversations(&c).unwrap().remove(0);
    assert!(family.muted && family.tab_opened_at.is_none());
    // A mute chosen in Harness stays when the service lists its chats again.
    set_muted(&c, family.id, false).unwrap();
    save(&c, "telegram", &serde_json::from_value(chat(true)).unwrap()).unwrap();
    assert!(!conversation(&c, family.id).unwrap().muted);
    set_tab(&c, family.id, true).unwrap();
    let mute = json!({ "mutes": [{ "conversation": "family", "muted": true }, { "conversation": "unknown", "muted": true }] });
    save(&c, "telegram", &serde_json::from_value(mute).unwrap()).unwrap();
    let family = conversation(&c, family.id).unwrap();
    assert!(family.muted && family.tab_opened_at.is_some());
    assert!(!has_conversation(&c, "telegram", "unknown").unwrap());
}

#[test]
fn a_message_that_says_it_opens_no_tab_is_kept_without_opening_one() {
    let c = database();
    let message = |id: &str, opens_tab: bool| json!({ "conversation": "5001", "id": id, "sender": "lena", "from_me": false, "read": false, "kind": "text",
        "text": id, "file_name": "", "mime": "", "sent_at": 1, "service_data": "", "opens_tab": opens_tab });
    let update = json!({ "conversations": [{ "address": "5001", "name": "#general · Tea Club", "group": true }], "messages": [message("plain", false)] });
    save(&c, "discord", &serde_json::from_value(update).unwrap()).unwrap();
    let id = conversations(&c).unwrap()[0].id;
    assert_eq!(conversation(&c, id).unwrap().tab_opened_at, None);
    save(&c, "discord", &serde_json::from_value(json!({ "messages": [message("mention", true)] })).unwrap()).unwrap();
    assert!(conversation(&c, id).unwrap().tab_opened_at.is_some());
}
