//! One message, as it arrives or among the older ones, put in an update with the names of its chat and sender.
//! Broadcast channels are left out: Telegram counts supergroups as channels too, so only those marked broadcast are.

use grammers_client::tl;

use crate::content::content_of;
use crate::names::{address, Directory};
use crate::protocol::{Edit, Event, Message};

/// The message's sender: the person or group it is from, else the chat itself, as in a chat with one person.
fn sender(m: &tl::types::Message, directory: &Directory) -> String {
    if m.out {
        return directory.own.clone();
    }
    m.from_id.as_ref().map(address).unwrap_or_else(|| address(&m.peer_id))
}

/// Whether Harness leaves the message out: a post in a broadcast channel.
fn is_left_out(m: &tl::types::Message, directory: &Directory) -> bool {
    m.post || directory.is_broadcast(&address(&m.peer_id))
}

/// Puts one message, and the names of its chat and sender, in `update`. `read`: whether the user has read it.
pub fn add(update: &mut Event, directory: &Directory, message: &tl::enums::Message, read: bool) {
    let tl::enums::Message::Message(m) = message else { return };
    if is_left_out(m, directory) {
        return;
    }
    let Some(content) = content_of(m) else { return };
    let conversation = directory.conversation(&m.peer_id, None);
    let sender = sender(m, directory);
    if !conversation.group {
        update.people.extend(directory.person(&conversation.address));
    } else if !m.out {
        update.people.extend(directory.person(&sender));
    }
    update.messages.push(Message {
        conversation: conversation.address.clone(),
        id: m.id.to_string(),
        sender,
        from_me: m.out,
        read: read || m.out,
        kind: content.kind.into(),
        text: content.text,
        file_name: content.file_name,
        mime: content.mime,
        sent_at: m.date.into(),
        service_data: String::new(),
    });
    update.conversations.push(conversation);
}

/// The new text of an edited message. Telegram also sends a message again when only its reactions or link preview
/// changed, marked to hide the edit: that is left out.
pub fn add_edit(update: &mut Event, directory: &Directory, message: &tl::enums::Message) {
    let tl::enums::Message::Message(m) = message else { return };
    if is_left_out(m, directory) || m.edit_hide || m.edit_date.is_none() {
        return;
    }
    let text = content_of(m).map(|c| c.text).unwrap_or_default();
    update.edits.push(Edit { conversation: address(&m.peer_id), id: m.id.to_string(), sender: sender(m, directory), from_me: m.out, text, deleted: false });
}
