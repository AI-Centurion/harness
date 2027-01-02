//! The older chats the phone sends after linking.

use whatsapp_rust::waproto::prelude::MessageField;
use whatsapp_rust::waproto::whatsapp as wa;
use whatsapp_rust::Jid;

use super::support::{helper, offline_client};
use crate::events::{chosen_names, older_chat};

fn older(id: &str, from_me: bool) -> wa::HistorySyncMsg {
    let mut key = wa::MessageKey::default();
    key.id = Some(id.into());
    key.from_me = Some(from_me);
    let mut text = wa::Message::default();
    text.conversation = Some(id.into());
    let mut web = wa::WebMessageInfo::default();
    web.key = MessageField::some(key);
    web.message = MessageField::some(text);
    let mut m = wa::HistorySyncMsg::default();
    m.message = MessageField::some(web);
    m
}

fn chat(id: &str, name: Option<&str>, unread: u32, messages: Vec<wa::HistorySyncMsg>) -> wa::Conversation {
    let mut chat = wa::Conversation::default();
    chat.id = id.into();
    chat.name = name.map(String::from);
    chat.unread_count = Some(unread);
    chat.messages = messages;
    chat
}

#[tokio::test]
async fn the_newest_unread_messages_of_a_chat_stay_unread() {
    let (helper, _) = helper("history-unread");
    let client = offline_client(&helper.folder).await;
    let own = Jid::pn("999");
    // Newest first: my reply does not count among the unread.
    let messages = vec![older("3", false), older("2", true), older("1", false), older("0", false), wa::HistorySyncMsg::default()];
    let update = older_chat(&helper, &client, Some(&own), &chat("111@s.whatsapp.net", Some("Ann"), 2, messages)).await;
    let read: Vec<(&str, bool)> = update.messages.iter().map(|m| (m.id.as_str(), m.read)).collect();
    assert_eq!(read, [("3", false), ("2", true), ("1", false), ("0", true)]);
    assert!(update.history);
    // Only a group's name is the chat's.
    assert!(update.conversations.iter().all(|c| c.name.is_empty()));
}

#[tokio::test]
async fn a_group_keeps_its_name_and_an_unreadable_chat_gives_nothing() {
    let (helper, _) = helper("history-group");
    let client = offline_client(&helper.folder).await;
    let group = older_chat(&helper, &client, None, &chat("120363@g.us", Some("Team"), 0, vec![])).await;
    assert_eq!((group.conversations[0].name.as_str(), group.conversations[0].group), ("Team", true));
    let unnamed = older_chat(&helper, &client, None, &chat("120363@g.us", Some(""), 0, vec![])).await;
    assert!(unnamed.conversations.is_empty());
    let unreadable = older_chat(&helper, &client, None, &chat("not an address", Some("X"), 0, vec![older("1", false)])).await;
    assert!(unreadable.is_empty_update() && unreadable.history);
}

#[tokio::test]
async fn the_names_people_chose_are_kept() {
    let (helper, _) = helper("history-names");
    let client = offline_client(&helper.folder).await;
    let pushname = |id: Option<&str>, name: Option<&str>| {
        let mut p = wa::Pushname::default();
        p.id = id.map(String::from);
        p.pushname = name.map(String::from);
        p
    };
    let chosen = [pushname(Some("111@s.whatsapp.net"), Some("Annie")), pushname(None, Some("x")), pushname(Some("111@s.whatsapp.net"), None), pushname(Some("bad"), Some("y"))];
    let update = chosen_names(&helper, &client, &chosen).await;
    assert_eq!(update.people.len(), 1);
    assert_eq!((update.people[0].address.as_str(), update.people[0].name.as_str()), ("111@s.whatsapp.net", "Annie"));
    assert_eq!(helper.names.person(&Jid::pn("111"), "").name, "Annie");
}

#[tokio::test]
async fn a_chat_that_does_not_say_how_many_are_unread_has_all_read() {
    let (helper, _) = helper("history-no-count");
    let client = offline_client(&helper.folder).await;
    let mut chat = chat("111@s.whatsapp.net", None, 0, vec![older("1", false)]);
    chat.unread_count = None;
    let update = older_chat(&helper, &client, None, &chat).await;
    assert!(update.messages[0].read);
}
