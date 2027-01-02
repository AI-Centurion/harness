//! What WhatsApp sends once connected: messages, older chats, names, and reads made on another device.

use std::sync::Arc;

use whatsapp_rust::types::events::{Event as WhatsAppEvent, LazyHistorySync};
use whatsapp_rust::wacore::types::presence::ReceiptType;
use whatsapp_rust::wacore::stanza::groups::GroupNotificationAction;
use whatsapp_rust::waproto::whatsapp as wa;
use whatsapp_rust::{Client, Jid, Server};

use crate::helper::Helper;
use crate::incoming::{add, Incoming};
use crate::names::address;
use crate::protocol::{Conversation, Event, ReadUpTo};

/// Passes on what `event` tells Harness about messages and names. The connection's own events are in connection.rs.
pub async fn on_message_event(helper: &Helper, client: &Arc<Client>, event: &WhatsAppEvent) {
    match event {
        WhatsAppEvent::Messages(batch) => {
            let mut update = Event::update();
            for m in batch.messages.iter() {
                add(&mut update, client, &helper.names, Incoming::live(&m.info, &m.message), false).await;
            }
            helper.output.update(update);
        }
        WhatsAppEvent::HistorySync(history) => on_history(helper, client, history).await,
        WhatsAppEvent::Receipt(r) if r.r#type == ReceiptType::ReadSelf || (r.r#type == ReceiptType::Read && r.source.is_from_me) => {
            let conversation = address(client, &r.source.chat).await.to_string();
            helper.output.update(Event { read_up_to: vec![ReadUpTo { conversation, at: r.timestamp.as_secs() }], ..Event::update() });
        }
        WhatsAppEvent::ContactUpdate(c) => {
            let action = &c.action;
            let saved = action.full_name.as_deref().or(action.first_name.as_deref()).unwrap_or_default();
            let jid = address(client, &c.jid).await;
            helper.names.save(&jid, saved);
            helper.output.update(Event { people: vec![helper.names.person(&jid, "")], ..Event::update() });
        }
        WhatsAppEvent::GroupUpdate(g) => match &*g.action {
            GroupNotificationAction::Subject { subject, .. } => helper.output.update(group_named(&g.group_jid, subject)),
            // This account may be among those added, in a group it did not know.
            GroupNotificationAction::Add { .. } => {
                if let Ok(group) = client.groups().fetch_metadata(&g.group_jid).await {
                    helper.output.update(group_named(&group.id, &group.subject.unwrap_or_default()));
                }
            }
            _ => {}
        },
        _ => {}
    }
}

pub fn group_named(group: &Jid, name: &str) -> Event {
    Event { conversations: vec![Conversation { address: group.to_string(), name: name.into(), group: true }], ..Event::update() }
}

/// Passes on every contact's and group's name.
pub async fn emit_names(helper: &Helper, client: &Client) {
    let mut update = Event { people: helper.names.everyone(), ..Event::update() };
    match client.groups().list_participating().await {
        Ok(groups) => update.conversations.extend(groups.into_iter().map(|g| Conversation { address: g.id.to_string(), name: g.subject.unwrap_or_default(), group: true })),
        Err(e) => log::warn!("could not list the groups: {e}"),
    }
    helper.output.update(update);
}

/// Passes on the older chats the phone sends after linking, one update per chat, then the names people chose.
pub async fn on_history(helper: &Helper, client: &Arc<Client>, history: &LazyHistorySync) {
    let own = client.pn();
    let mut chats = history.stream();
    loop {
        match chats.next_conversation() {
            Ok(Some(chat)) => helper.output.update(older_chat(helper, client, own.as_ref(), &chat).await),
            Ok(None) => break,
            Err(e) => return log::warn!("unreadable older chats: {e}"),
        }
    }
    if let Ok(rest) = chats.remainder() {
        helper.output.update(chosen_names(helper, client, &rest.pushnames).await);
    }
}

/// One chat's older messages, newest first, and the group's name. `own`: this account's address.
pub async fn older_chat(helper: &Helper, client: &Client, own: Option<&Jid>, chat: &wa::Conversation) -> Event {
    let mut update = Event { history: true, ..Event::update() };
    let Ok(jid) = chat.id.parse::<Jid>() else { return update };
    let mut unread = chat.unread_count.unwrap_or(0) as i64;
    for m in chat.messages.iter().filter_map(|m| m.message.as_option()) {
        let Some(incoming) = Incoming::older(&jid, own, m) else { continue };
        let read = unread <= 0;
        if !incoming.from_me {
            unread -= 1;
        }
        add(&mut update, client, &helper.names, incoming, read).await;
    }
    if let Some(name) = chat.name.as_deref().filter(|n| !n.is_empty() && jid.server == Server::Group) {
        update.conversations.push(Conversation { address: jid.to_string(), name: name.into(), group: true });
    }
    update
}

/// The names people chose for themselves, as the older chats list them.
pub async fn chosen_names(helper: &Helper, client: &Client, chosen: &[wa::Pushname]) -> Event {
    let mut update = Event::update();
    for p in chosen {
        let (Some(id), Some(name)) = (p.id.as_deref(), p.pushname.as_deref()) else { continue };
        let Ok(jid) = id.parse::<Jid>() else { continue };
        update.people.push(helper.names.person(&address(client, &jid).await, name));
    }
    update
}
