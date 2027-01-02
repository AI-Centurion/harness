//! Older messages: the newest chats with their last message at each start, and right after signing in, each chat's
//! newest messages as well.

use grammers_client::tl;

use crate::account::Account;
use crate::events::is_muted;
use crate::helper::Helper;
use crate::incoming::add;
use crate::names::{address, chat_of, Directory};
use crate::protocol::Event;

/// How many of each chat's newest messages are fetched after signing in.
pub const MESSAGES_PER_CHAT: i32 = 20;

/// A chat the user can read, and the newest of its messages the user has read.
pub struct Chat {
    pub address: String,
    pub read_up_to: i32,
}

/// The chats in `dialogs` and their last messages, leaving out broadcast channels. A chat muted in Telegram says so.
pub fn chats_of(dialogs: &tl::enums::messages::Dialogs, own: &str, now: i64) -> (Event, Vec<Chat>) {
    let (list, messages, chats, users) = match dialogs {
        tl::enums::messages::Dialogs::Dialogs(d) => (&d.dialogs, &d.messages, &d.chats, &d.users),
        tl::enums::messages::Dialogs::Slice(d) => (&d.dialogs, &d.messages, &d.chats, &d.users),
        tl::enums::messages::Dialogs::NotModified(_) => return (Event { history: true, ..Event::update() }, Vec::new()),
    };
    let directory = Directory::new(users, chats, own);
    let mut update = Event { history: true, people: users.iter().map(crate::names::person).collect(), ..Event::update() };
    let mut found = Vec::new();
    for dialog in list {
        let tl::enums::Dialog::Dialog(d) = dialog else { continue };
        let chat = address(&d.peer);
        if directory.is_broadcast(&chat) {
            continue;
        }
        update.conversations.push(directory.conversation(&d.peer, Some(is_muted(&d.notify_settings, now))));
        let last = messages.iter().filter(|m| message_in(m, &chat) == Some(d.top_message));
        for m in last {
            add(&mut update, &directory, m, message_id(m) <= d.read_inbox_max_id);
        }
        found.push(Chat { address: chat, read_up_to: d.read_inbox_max_id });
    }
    (update, found)
}

/// The ID of message `m` when it is in the chat at `chat`.
fn message_in(m: &tl::enums::Message, chat: &str) -> Option<i32> {
    let tl::enums::Message::Message(m) = m else { return None };
    (address(&m.peer_id) == chat).then_some(m.id)
}

fn message_id(m: &tl::enums::Message) -> i32 {
    match m {
        tl::enums::Message::Message(m) => m.id,
        tl::enums::Message::Service(m) => m.id,
        tl::enums::Message::Empty(m) => m.id,
    }
}

/// The older messages in `messages`, those up to `read_up_to` read.
pub fn older_messages(messages: &tl::enums::messages::Messages, read_up_to: i32, own: &str) -> Event {
    let (list, chats, users) = match messages {
        tl::enums::messages::Messages::Messages(m) => (&m.messages, &m.chats, &m.users),
        tl::enums::messages::Messages::Slice(m) => (&m.messages, &m.chats, &m.users),
        tl::enums::messages::Messages::ChannelMessages(m) => (&m.messages, &m.chats, &m.users),
        tl::enums::messages::Messages::NotModified(_) => return Event { history: true, ..Event::update() },
    };
    let directory = Directory::new(users, chats, own);
    let mut update = Event { history: true, ..Event::update() };
    for m in list {
        add(&mut update, &directory, m, message_id(m) <= read_up_to);
    }
    update
}

/// Passes on the newest chats, and with `with_messages` their newest messages.
pub async fn fetch<A: Account>(helper: &Helper<A>, own: &str, with_messages: bool, now: i64) -> Result<(), String> {
    let dialogs = helper.account.dialogs().await?;
    let (update, chats) = chats_of(&dialogs, own, now);
    helper.output.update(update);
    if !with_messages {
        return Ok(());
    }
    for chat in chats {
        match helper.account.history(chat_of(&chat.address)?, MESSAGES_PER_CHAT).await {
            Ok(messages) => helper.output.update(older_messages(&messages, chat.read_up_to, own)),
            Err(e) => log::warn!("could not fetch older messages: {e}"),
        }
    }
    Ok(())
}
