//! What to save of a chat's messages: first what opens no tab, then the new messages that do. Saving the same message
//! twice keeps one, as the inbox's tables take a message's id once per conversation.

use super::super::store::{ConversationUpdate, Edit, MessageUpdate, PersonUpdate, ReadUpTo, Update};
use super::chat::{Chat, Member};
use super::messages::Read;

/// What `updates` needs to know of the chat besides its messages.
pub struct ChatState<'a> {
    pub chat: &'a Chat,
    pub name: String,
    pub members: &'a [Member],
    /// When the first look was, in seconds: older messages open no tab.
    pub since: i64,
}

pub fn updates(state: &ChatState, messages: Vec<Read>) -> [Update; 2] {
    let chat = state.chat;
    let members = state.members.iter().map(|m| (m.id.clone(), m.name.clone()));
    // Someone who has left the chat is no longer a member, but their messages stay.
    let senders = messages.iter().map(|m| (m.sender.clone(), m.sender_name.clone()));
    let mut people: Vec<PersonUpdate> = Vec::new();
    for (address, name) in members.chain(senders).filter(|(id, name)| !id.is_empty() && !name.is_empty()) {
        if !people.iter().any(|p| p.address == address) {
            people.push(PersonUpdate { address, name, placeholder: false });
        }
    }
    let edits = messages.iter().filter(|m| m.edited || m.deleted).map(|m| edit(&chat.id, m)).collect();
    let is_read = |m: &Read| m.from_me || m.sent_at <= chat.read_at;
    let opens_tab = |m: &Read| !is_read(m) && m.sent_at > state.since;
    let (opening, quiet): (Vec<Read>, Vec<Read>) = messages.into_iter().filter(|m| !m.deleted).partition(opens_tab);
    let saved = |list: Vec<Read>| list.into_iter().map(|m| message_update(&chat.id, is_read(&m), m)).collect();
    [
        Update {
            people,
            conversations: vec![ConversationUpdate { address: chat.id.clone(), name: state.name.clone(), group: chat.group, muted: None }],
            messages: saved(quiet),
            history: true,
            read_up_to: vec![ReadUpTo { conversation: chat.id.clone(), at: chat.read_at }],
            ..Update::default()
        },
        Update { messages: saved(opening), edits, ..Update::default() },
    ]
}

pub fn message_update(chat: &str, read: bool, m: Read) -> MessageUpdate {
    MessageUpdate {
        conversation: chat.into(),
        id: m.id,
        sender: m.sender,
        from_me: m.from_me,
        read,
        kind: m.kind,
        text: m.text,
        file_name: m.file_name,
        mime: m.mime,
        sent_at: m.sent_at,
        service_data: m.service_data,
        email: None,
        opens_tab: true,
    }
}

fn edit(chat: &str, m: &Read) -> Edit {
    Edit { conversation: chat.into(), id: m.id.clone(), sender: m.sender.clone(), from_me: m.from_me, text: if m.deleted { String::new() } else { m.text.clone() }, deleted: m.deleted, media: None }
}
