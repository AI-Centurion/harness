//! Acknowledging every delivery, or the relay sends it again (PROTOCOL.md 9.3).

use crate::client::Client;
use crate::client::requests::device_address;
use crate::crypto::new_uuid;
use crate::transport::addresses::ACKNOWLEDGE;
use crate::wire::{FieldValue, Message};

/// Sends the collected acknowledgements every few seconds until the helper stops.
pub fn keep_acknowledging(client: &Client) {
    while super::pings::sleep_unless_stopping(client, client.timing.acknowledgements) {
        send_acknowledgements(client);
    }
}

pub fn send_acknowledgements(client: &Client) {
    let ids: Vec<String> = client
        .live
        .take_acknowledgements()
        .into_iter()
        .filter(|id| !id.is_empty())
        .collect();
    if ids.is_empty() {
        return;
    }
    let browser = device_address(&client.session().browser);
    let request = acknowledgement(client.request_header(&new_uuid()), &ids, &browser);
    if let Err(e) = client.post_json(ACKNOWLEDGE, &request) {
        log::warn!("could not acknowledge deliveries: {}", e.for_user());
        client.live.put_back_acknowledgements(ids);
    }
}

/// The acknowledgement of `ids`, each with the browser's address.
pub fn acknowledgement(header: Message, ids: &[String], browser: &Message) -> Message {
    let entries = ids
        .iter()
        .map(|id| {
            FieldValue::Message(
                Message::new(2)
                    .text(1, id.clone())
                    .message(2, browser.clone()),
            )
        })
        .collect();
    Message::new(4)
        .message(1, header)
        .message(2, Message::new(0))
        .with(4, FieldValue::List(entries))
}
