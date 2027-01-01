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
