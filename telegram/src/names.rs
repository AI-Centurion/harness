//! Addresses and names. A conversation's address is its chat's ID as Telegram's Bot API writes it: a person's ID, a
//! basic group's negated, a supergroup's after -100. Telegram sends the people and chats along with the messages that
//! name them, so nothing is kept here between updates.

use std::collections::HashMap;

use grammers_client::tl;
use grammers_session::types::PeerId;

use crate::protocol::{Conversation, Person};

pub fn address(peer: &tl::enums::Peer) -> String {
    PeerId::from(peer.clone()).bot_api_dialog_id_unchecked().to_string()
}

pub fn chat_of(address: &str) -> Result<PeerId, String> {
    address.parse().ok().and_then(PeerId::from_bot_api_dialog_id).ok_or_else(|| format!("not a Telegram chat: {address}"))
}

/// A person's name: the one they gave, else their username or phone number, which only stand in until a name is known.
pub fn person(user: &tl::enums::User) -> Person {
    let (id, name, placeholder) = match user {
        tl::enums::User::Empty(u) => (u.id, "Unknown person".to_string(), true),
        tl::enums::User::User(u) => {
            let given = [u.first_name.as_deref(), u.last_name.as_deref()].into_iter().flatten().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" ");
            let stand_in = u.username.as_ref().map(|n| format!("@{n}")).or_else(|| u.phone.as_ref().map(|p| format!("+{p}")));
            match (given.is_empty(), stand_in) {
                (false, _) => (u.id, given, false),
                (true, Some(stand_in)) => (u.id, stand_in, true),
                (true, None) => (u.id, if u.deleted { "Deleted account" } else { "Unknown person" }.to_string(), true),
            }
        }
    };
    Person { address: PeerId::user_unchecked(id).bot_api_dialog_id_unchecked().to_string(), name, placeholder }
}

/// A group's or channel's title, and whether it is a broadcast channel, which Harness leaves out.
struct ChatInfo {
    title: String,
    broadcast: bool,
}

/// The people and chats that came with an update.
#[derive(Default)]
pub struct Directory {
    people: HashMap<String, Person>,
    chats: HashMap<String, ChatInfo>,
    /// This account's address.
    pub own: String,
}

impl Directory {
    pub fn new(users: &[tl::enums::User], chats: &[tl::enums::Chat], own: &str) -> Directory {
        let people = users.iter().map(person).map(|p| (p.address.clone(), p)).collect();
        let chats = chats.iter().filter_map(chat_info).collect();
        Directory { people, chats, own: own.into() }
    }

    pub fn person(&self, address: &str) -> Option<Person> {
        self.people.get(address).cloned()
    }

    /// Whether the chat at `address` is a broadcast channel.
    pub fn is_broadcast(&self, address: &str) -> bool {
        self.chats.get(address).is_some_and(|c| c.broadcast)
    }

    /// The conversation at `peer`: a person's chat, named after them elsewhere, or a group with its title.
    pub fn conversation(&self, peer: &tl::enums::Peer, muted: Option<bool>) -> Conversation {
        let address = address(peer);
        let group = !matches!(peer, tl::enums::Peer::User(_));
        let name = if group { self.chats.get(&address).map(|c| c.title.clone()).unwrap_or_default() } else { String::new() };
        Conversation { address, name, group, muted }
    }
}

fn chat_info(chat: &tl::enums::Chat) -> Option<(String, ChatInfo)> {
    let (id, title, broadcast) = match chat {
        tl::enums::Chat::Chat(c) => (PeerId::chat_unchecked(c.id), c.title.clone(), false),
        tl::enums::Chat::Forbidden(c) => (PeerId::chat_unchecked(c.id), c.title.clone(), false),
        tl::enums::Chat::Channel(c) => (PeerId::channel_unchecked(c.id), c.title.clone(), c.broadcast),
        tl::enums::Chat::ChannelForbidden(c) => (PeerId::channel_unchecked(c.id), c.title.clone(), c.broadcast),
        _ => return None,
    };
    Some((id.bot_api_dialog_id_unchecked().to_string(), ChatInfo { title, broadcast }))
}
