//! One message, as it arrives live or among the older chats, put in an update with the names of its chat and sender.

use whatsapp_rust::waproto::whatsapp as wa;
use whatsapp_rust::wacore::proto_helpers::MessageExt;
use whatsapp_rust::wacore::types::message::{EditAttribute, MessageInfo};
use whatsapp_rust::{Client, Jid, Server};

use crate::content::{content_of, edit_of, ServiceData};
use crate::names::{address, Names};
use crate::protocol::{Conversation, Edit, Event, Message};

/// A message, whichever way it came.
pub struct Incoming<'a> {
    pub chat: Jid,
    pub sender: Jid,
    pub from_me: bool,
    pub id: String,
    /// The name the sender chose, when the message carries it.
    pub chosen_name: String,
    pub sent_at: i64,
    pub message: &'a wa::Message,
    /// Whether the message replaces the text of an earlier one with this ID.
    pub is_edit: bool,
}

impl<'a> Incoming<'a> {
    pub fn live(info: &MessageInfo, message: &'a wa::Message) -> Incoming<'a> {
        let source = &info.source;
        Incoming {
            chat: source.chat.clone(),
            sender: source.sender.clone(),
            from_me: source.is_from_me,
            id: info.id.to_string(),
            chosen_name: info.push_name.to_string(),
            sent_at: info.timestamp.as_secs(),
            message: message.get_base_message(),
            is_edit: matches!(info.edit, EditAttribute::MessageEdit | EditAttribute::AdminEdit),
        }
    }

    /// A message of the older chats in `chat`. None when it holds no message or `own` is not known yet.
    pub fn older(chat: &Jid, own: Option<&Jid>, web: &'a wa::WebMessageInfo) -> Option<Incoming<'a>> {
        let key = web.key.as_option()?;
        let from_me = key.from_me.unwrap_or(false);
        let participant = key.participant.as_deref().or(web.participant.as_deref()).and_then(|p| p.parse().ok());
        let sender = match (from_me, chat.server == Server::Group) {
            (true, _) => own?.clone(),
            (false, true) => participant?,
            (false, false) => chat.clone(),
        };
        Some(Incoming {
            chat: chat.clone(),
            sender,
            from_me,
            id: key.id.clone()?,
            chosen_name: web.push_name.clone().unwrap_or_default(),
            sent_at: web.message_timestamp.unwrap_or(0) as i64,
            message: web.message.as_option()?.get_base_message(),
            is_edit: false,
        })
    }
}

/// Puts one message, and the names of its chat and sender, in `update`. `read`: whether the user has read it.
pub async fn add(update: &mut Event, client: &Client, names: &Names, m: Incoming<'_>, read: bool) {
    if !matches!(m.chat.server, Server::Pn | Server::Lid | Server::Group) {
        return; // Status updates, broadcasts and channels.
    }
    let group = m.chat.server == Server::Group;
    let chat = address(client, &m.chat).await;
    let sender = address(client, &m.sender).await;
    let (chat_address, sender_address) = (chat.to_string(), sender.to_string());
    if let Some(change) = m.message.protocol_message.as_option() {
        update.edits.extend(edit_of(change, &chat_address, &sender_address, m.from_me));
        return;
    }
    let Some(content) = content_of(m.message) else { return };
    if m.is_edit {
        update.edits.push(Edit { conversation: chat_address, id: m.id, sender: sender_address, from_me: m.from_me, text: content.text, deleted: false });
        return;
    }
    let service_data = ServiceData::new(m.chat.to_string(), m.sender.to_string(), &content.media).write();
    update.conversations.push(Conversation { address: chat_address.clone(), name: String::new(), group });
    if !group {
        let chosen = if m.from_me { "" } else { &m.chosen_name };
        update.people.push(names.person(&chat, chosen));
    } else if !m.from_me {
        update.people.push(names.person(&sender, &m.chosen_name));
    }
    update.messages.push(Message {
        conversation: chat_address,
        id: m.id,
        sender: sender_address,
        from_me: m.from_me,
        read: read || m.from_me,
        kind: content.kind.into(),
        text: content.text,
        file_name: content.file_name,
        mime: content.mime,
        sent_at: m.sent_at,
        service_data,
    });
}
