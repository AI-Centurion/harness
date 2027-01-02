//! Live updates: messages in direct chats and groups, edits, mutes and reads, and broadcast channels left out.

use grammers_client::tl;
use serde_json::json;

use super::made_up::*;
use crate::events::{is_muted, update_of};
use crate::names::Directory;

const NOW: i64 = 1_800_000_000;

fn directory() -> Directory {
    let chats = [basic_group(FAMILY, "Family"), channel(TEAM, "Team", false), channel(NEWS, "News", true)];
    Directory::new(&[maria(), me()], &chats, "999")
}

fn as_json(updates: &[tl::enums::Update]) -> serde_json::Value {
    serde_json::to_value(update_of(updates, &directory(), NOW)).unwrap()
}

#[test]
fn a_direct_message_names_its_sender_and_opens_a_conversation() {
    let update = as_json(&[new_message(message(5, to_user(MARIA), None, false, "Hi"))]);
    assert_eq!(update["conversations"], json!([{ "address": "111", "name": "", "group": false }]));
    assert_eq!(update["people"], json!([{ "address": "111", "name": "Maria", "placeholder": false }]));
    let m = &update["messages"][0];
    assert_eq!((m["conversation"].as_str(), m["id"].as_str(), m["sender"].as_str()), (Some("111"), Some("5"), Some("111")));
    assert_eq!((m["from_me"].as_bool(), m["read"].as_bool(), m["sent_at"].as_i64()), (Some(false), Some(false), Some(1_700_000_005)));
}

#[test]
fn my_own_message_is_read_and_from_me() {
    let update = as_json(&[new_message(message(6, to_user(MARIA), None, true, "Hello"))]);
    assert_eq!(update["messages"][0]["sender"], "999");
    assert_eq!(update["messages"][0]["read"], true);
    assert_eq!(update["people"][0]["name"], "Maria");
}

#[test]
fn basic_groups_and_supergroups_are_groups_with_their_titles() {
    let update = as_json(&[
        new_message(message(7, to_chat(FAMILY), Some(to_user(MARIA)), false, "Dinner?")),
        new_channel_message(message(8, to_channel(TEAM), Some(to_user(MARIA)), false, "Standup")),
    ]);
    assert_eq!(update["conversations"], json!([
        { "address": "-222", "name": "Family", "group": true },
        { "address": "-1000000000333", "name": "Team", "group": true },
    ]));
    assert_eq!(update["messages"][1]["sender"], "111");
}

#[test]
fn a_broadcast_channel_is_left_out() {
    let mut post = message(9, to_channel(NEWS), None, false, "Breaking");
    assert!(update_of(&[new_channel_message(post.clone())], &directory(), NOW).is_empty_update());
    // A post says so even when the channel did not come with the update.
    post.post = true;
    post.peer_id = to_channel(555);
    assert!(update_of(&[new_channel_message(post)], &directory(), NOW).is_empty_update());
}

#[test]
fn an_edit_gives_the_new_text_and_a_hidden_one_is_left_out() {
    let mut edited = message(5, to_user(MARIA), None, false, "Hi there");
    let edit = |m: &tl::types::Message| tl::enums::Update::EditMessage(tl::types::UpdateEditMessage { message: m.clone().into(), pts: 1, pts_count: 1 });
    assert!(update_of(&[edit(&edited)], &directory(), NOW).is_empty_update());
    edited.edit_date = Some(1);
    let update = as_json(&[edit(&edited)]);
    assert_eq!(update["edits"], json!([{ "conversation": "111", "id": "5", "sender": "111", "from_me": false, "text": "Hi there", "deleted": false }]));
    edited.edit_hide = true;
    assert!(update_of(&[edit(&edited)], &directory(), NOW).is_empty_update());
}

#[test]
fn muting_in_telegram_is_passed_on() {
    let mute = |until| {
        tl::enums::Update::NotifySettings(tl::types::UpdateNotifySettings {
            peer: tl::enums::NotifyPeer::Peer(tl::types::NotifyPeer { peer: to_chat(FAMILY) }),
            notify_settings: settings(until),
        })
    };
    assert_eq!(as_json(&[mute(Some(2_000_000_000))])["mutes"], json!([{ "conversation": "-222", "muted": true }]));
    assert_eq!(as_json(&[mute(None)])["mutes"], json!([{ "conversation": "-222", "muted": false }]));
    assert!(!is_muted(&settings(Some(NOW as i32)), NOW));
}

#[test]
fn a_chat_read_on_another_device_is_read_here_once_nothing_is_left_unread() {
    let read = |still_unread_count| {
        tl::enums::Update::ReadHistoryInbox(tl::types::UpdateReadHistoryInbox {
            folder_id: None,
            peer: to_user(MARIA),
            top_msg_id: None,
            max_id: 5,
            still_unread_count,
            pts: 1,
            pts_count: 1,
        })
    };
    assert_eq!(as_json(&[read(0)])["read_up_to"], json!([{ "conversation": "111", "at": NOW }]));
    assert!(update_of(&[read(2)], &directory(), NOW).is_empty_update());
    let channel_read = tl::enums::Update::ReadChannelInbox(tl::types::UpdateReadChannelInbox { folder_id: None, channel_id: TEAM, max_id: 8, still_unread_count: 0, pts: 1 });
    assert_eq!(as_json(&[channel_read])["read_up_to"][0]["conversation"], "-1000000000333");
}
