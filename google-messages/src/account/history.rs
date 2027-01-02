//! Loading a conversation's older messages (PROTOCOL.md 11.3).

use super::messages::status_of;
use super::records::translate;
use crate::client::Client;
use crate::exchange::Event;
use crate::wire::{Fields, Message};

const LIST_MESSAGES: i64 = 2;
/// Loaded when a conversation is first seen.
const NEWEST: i64 = 50;
/// At most this many to catch up on what arrived while the helper was away.
const CATCH_UP: usize = 500;

/// Loads the newest messages of a conversation first seen since the helper started.
pub fn load_newest(client: &Client, conversation_id: &str) {
    if !client
        .account()
        .history_loaded
        .insert(conversation_id.to_string())
    {
        return;
    }
    match page(client, conversation_id, None) {
        Ok((records, _)) => send_older(client, conversation_id, &records),
        Err(e) => {
            log::warn!("could not load older messages: {e}");
            client.account().history_loaded.remove(conversation_id);
        }
    }
}

/// Loads pages back to the first message the helper knows, or at most 500 messages.
pub fn catch_up(client: &Client, conversation_id: &str) {
    let mut continuation = None;
    let mut loaded = Vec::new();
    while loaded.len() < CATCH_UP {
        let Ok((records, next)) = page(client, conversation_id, continuation.clone()) else {
            break;
        };
        let reached_known = records
            .iter()
            .any(|r| client.account().messages.contains_key(&r.text(1)));
        let before = loaded.len();
        loaded.extend(records);
        if reached_known || loaded.len() == before || next.is_none() || next == continuation {
            break;
        }
        continuation = next;
    }
    send_older(client, conversation_id, &loaded);
}

/// A continuation: {1 message ID, 2 time in milliseconds}.
type Continuation = Option<(String, i64)>;

/// One page, newest first, and where to continue. Messages not older than the continuation are dropped.
fn page(
    client: &Client,
    conversation_id: &str,
    from: Continuation,
) -> Result<(Vec<Fields>, Continuation), String> {
    let mut body = Message::new(5).text(2, conversation_id).int(3, NEWEST);
    if let Some((id, millis)) = &from {
        body = body.message(5, Message::new(2).text(1, id.clone()).int(2, *millis));
    }
    let reply = client.ask_phone(LIST_MESSAGES, Some(body), false)?;
    let mut records = reply.messages(2);
    if let Some((_, millis)) = &from {
        records.retain(|r| r.int(5) / 1000 < *millis);
    }
    let given = reply.message(5);
    let next = if given.has(1) {
        Some((given.text(1), given.int(2)))
    } else {
        records
            .last()
            .map(|oldest| (oldest.text(1), oldest.int(5) / 1000))
    };
    Ok((records, next))
}

/// Sends older messages as history. In an unread conversation, those after the user's own last message are unread.
fn send_older(client: &Client, conversation_id: &str, records: &[Fields]) {
    let unread = client
        .account()
        .conversations
        .get(conversation_id)
        .is_some_and(|c| c.unread);
    let read_up_to = if unread {
        records
            .iter()
            .filter(|r| status_of(r) < 100)
            .map(|r| r.int(5))
            .max()
            .unwrap_or(0)
    } else {
        i64::MAX
    };
    let translated = translate(&mut client.account(), records, read_up_to);
    client.output.update(Event {
        messages: translated.messages,
        edits: translated.edits,
        history: true,
        ..Event::update()
    });
}
