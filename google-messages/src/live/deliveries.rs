//! The items of the live connection, and the phone's deliveries in them (PROTOCOL.md 8.3 and 9.2).

use std::sync::atomic::Ordering;

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::PhoneReply;
use crate::client::Client;
use crate::crypto::payload;
use crate::wire::{Fields, JsonFields};

/// Data from the phone.
const ROUTE_PHONE_DATA: i64 = 19;
/// Pairing news of the QR way, which also says when the phone removed this device.
const ROUTE_PAIRING_NEWS: i64 = 14;
const TAKE_OVER: i64 = 16;
/// The take-over reply that says this client was signed out.
const SIGNED_OUT_REPLY: [u8; 2] = [0x72, 0x00];
const DECRYPTION_FAILURES_BEFORE_SIGN_OUT: u32 = 20;

/// Counts the deliveries the relay sends again at the start of a stream.
#[derive(Default)]
pub struct OldDeliveries(i64);

pub fn handle_item(client: &Client, item: &Value, old: &mut OldDeliveries) {
    let item = JsonFields::new(item);
    if item.has(4) {
        old.0 = item.message(4).int(1);
    }
    if item.has(2) {
        let is_old = old.0 > 0;
        old.0 -= 1;
        handle_delivery(client, item.message(2), is_old);
    }
}

fn handle_delivery(client: &Client, delivery: JsonFields, old: bool) {
    client.live.acknowledge(delivery.text(1));
    let data = Fields::parse(&delivery.bytes(12)).unwrap_or_default();
    match delivery.int(2) {
        ROUTE_PHONE_DATA => handle_phone_data(client, &data, &delivery.text(1), old),
        ROUTE_PAIRING_NEWS if data.has(5) && client.paired.load(Ordering::SeqCst) => {
            client
                .signed_out("The phone removed this computer from Google Messages. Sign in again.");
        }
        _ => {}
    }
}

fn handle_phone_data(client: &Client, data: &Fields, delivery_id: &str, old: bool) {
    let request_id = data.text(1);
    let action = data.int(4);
    let unencrypted = data.bytes(5);
    super::pings::heard_from_phone(client);
    if action == TAKE_OVER
        && unencrypted == SIGNED_OUT_REPLY
        && request_id == client.live.running_session_id()
    {
        client.signed_out("Google Messages signed this computer out. Sign in again.");
        return;
    }
    if !data.has(8) && !data.has(11) && action != 44 && action != 45 {
        return;
    }
    let keys = client.session().request_keys();
    let decrypted = if data.has(8) {
        match payload::decrypt(&keys, &data.bytes(8)) {
            Ok(decrypted) => {
                client.live.decryption_failures.store(0, Ordering::SeqCst);
                decrypted
            }
            Err(e) => {
                log::warn!("could not decrypt a delivery: {e}");
                let failures = client
                    .live
                    .decryption_failures
                    .fetch_add(1, Ordering::SeqCst)
                    + 1;
                if failures >= DECRYPTION_FAILURES_BEFORE_SIGN_OUT {
                    client.signed_out("The phone no longer knows this computer. Sign in again.");
                }
                return;
            }
        }
    } else {
        Vec::new()
    };
    if data.has(11) {
        log_account_change(&keys, &data.bytes(11));
    }
    if client
        .live
        .is_repeat(delivery_id, Sha256::digest(&decrypted).into())
    {
        return;
    }
    let reply = PhoneReply {
        unencrypted,
        decrypted,
    };
    if client.live.deliver_reply(&request_id, reply.clone()) {
        return;
    }
    if action == TAKE_OVER && client.live.running.load(Ordering::SeqCst) {
        let update = Fields::parse(&reply.decrypted).unwrap_or_default();
        crate::account::updates::handle_update(client, &update, old);
    }
}

/// The account on the phone changed: {2 {1 account, 2 enabled}}. Only logged, without the account's name.
fn log_account_change(keys: &crate::crypto::RequestKeys, encrypted: &[u8]) {
    if let Ok(change) = payload::decrypt(keys, encrypted).and_then(|d| Fields::parse(&d)) {
        log::warn!(
            "the phone's account changed; enabled: {}",
            change.message(2).boolean(2)
        );
    }
}
