//! Older messages: the chats at each start, and their newest messages right after signing in.

use grammers_client::tl;
use serde_json::json;

use super::made_up::*;
use super::support::{helper, MadeUpAccount};
use crate::history::{chats_of, fetch, older_messages, MESSAGES_PER_CHAT};

const NOW: i64 = 1_800_000_000;

fn dialogs() -> tl::enums::messages::Dialogs {
    tl::types::messages::Dialogs {
        dialogs: vec![
            dialog(to_user(MARIA), 5, 4, None),
            dialog(to_chat(FAMILY), 7, 7, Some(2_000_000_000)),
            dialog(to_channel(NEWS), 9, 9, None),
        ],
        messages: vec![
            message(5, to_user(MARIA), None, false, "Are you coming?").into(),
            message(7, to_chat(FAMILY), Some(to_user(MARIA)), false, "Dinner at 8").into(),
            message(9, to_channel(NEWS), None, false, "Breaking").into(),
        ],
        chats: vec![basic_group(FAMILY, "Family"), channel(NEWS, "News", true)],
        users: vec![maria(), me()],
    }
    .into()
}

#[test]
fn the_chats_come_with_their_last_message_and_mute_but_not_broadcast_channels() {
    let (update, chats) = chats_of(&dialogs(), "999", NOW);
    let update = serde_json::to_value(update).unwrap();
    assert_eq!(update["history"], true);
    let from_dialogs: Vec<_> = update["conversations"].as_array().unwrap().iter().filter(|c| c.get("muted").is_some()).cloned().collect();
    assert_eq!(from_dialogs, [
        json!({ "address": "111", "name": "", "group": false, "muted": false }),
        json!({ "address": "-222", "name": "Family", "group": true, "muted": true }),
    ]);
    let messages: Vec<_> = update["messages"].as_array().unwrap().iter().map(|m| (m["id"].as_str().unwrap().to_string(), m["read"].as_bool().unwrap())).collect();
    assert_eq!(messages, [("5".to_string(), false), ("7".to_string(), true)]);
    assert!(!update.to_string().contains("Breaking"));
    let found: Vec<_> = chats.iter().map(|c| (c.address.as_str(), c.read_up_to)).collect();
    assert_eq!(found, [("111", 4), ("-222", 7)]);
}

#[test]
fn older_messages_are_read_up_to_where_the_user_read() {
    let messages: tl::enums::messages::Messages = tl::types::messages::Messages {
        messages: vec![message(3, to_user(MARIA), None, false, "First").into(), message(4, to_user(MARIA), None, false, "Second").into()],
        topics: Vec::new(),
        chats: Vec::new(),
        users: vec![maria()],
    }
    .into();
    let update = older_messages(&messages, 3, "999");
    assert!(update.history);
    assert_eq!(update.messages.iter().map(|m| m.read).collect::<Vec<_>>(), [true, false]);
}

#[tokio::test]
async fn after_signing_in_each_chats_newest_messages_are_fetched_and_otherwise_only_the_chats() {
    let (helper, written, _) = helper("history", MadeUpAccount { dialogs: dialogs(), ..MadeUpAccount::default() });
    fetch(&helper, "999", false, NOW).await.unwrap();
    assert_eq!(helper.account.asked(), ["dialogs"]);
    fetch(&helper, "999", true, NOW).await.unwrap();
    let per_chat = format!(" {MESSAGES_PER_CHAT}");
    assert_eq!(helper.account.asked()[1..], ["dialogs".to_string(), format!("history 111{per_chat}"), format!("history -222{per_chat}")]);
    assert_eq!(written.events().len(), 2, "empty histories send nothing");
}
