//! Marking a conversation read on the phone, up to the newest of the messages Harness lists (PROTOCOL.md 14.1).
//! Harness lists them in no set order, so the newest is found by the times the helper kept.

use crate::account::addresses::conversation_id;
use crate::client::Client;
use crate::client::requests::PhoneRequest;
use crate::exchange::MessageToMarkRead;
use crate::wire::Message;

const MARK_READ: i64 = 10;

pub fn mark_read(
    client: &Client,
    conversation: &str,
    messages: &[MessageToMarkRead],
) -> Result<(), String> {
    let conversation = conversation_id(conversation)?;
    let Some(newest) = newest_phone_message(client, messages) else {
        return Ok(());
    };
    let body = Message::new(3).text(2, conversation).text(3, newest);
    client
        .send_to_phone(&PhoneRequest::new(MARK_READ, Some(body)))
        .map_err(|e| e.for_user())
}

/// The phone's ID of the newest listed message. A message the helper has not seen counts as the oldest, unless
/// it has seen none of them: then the last listed one is taken.
fn newest_phone_message(client: &Client, messages: &[MessageToMarkRead]) -> Option<String> {
    let account = client.account();
    let known = messages
        .iter()
        .filter_map(|m| account.phone_message(&m.id))
        .max_by_key(|(_, kept)| kept.time)
        .map(|(id, _)| id.clone());
    known.or_else(|| messages.last().map(|m| m.id.clone()))
}
