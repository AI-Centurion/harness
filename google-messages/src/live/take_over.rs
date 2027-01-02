//! Making this client the one that receives updates, and what follows each connection (PROTOCOL.md 9.5).

use std::sync::atomic::Ordering;

use crate::client::Client;
use crate::client::requests::{PhoneRequest, RequestData, TimeToLive};

const TAKE_OVER: i64 = 16;

/// Sends the take-over request with a new running session ID. Updates then answer that ID.
pub fn take_over(client: &Client) {
    let request_id = client.live.new_running_session_id();
    let request = PhoneRequest {
        request_id,
        action: TAKE_OVER,
        data: RequestData::None,
        message_kind: crate::client::requests::ORDINARY,
        time_to_live: TimeToLive::Unset,
    };
    client.live.taken_over.store(false, Ordering::SeqCst);
    if let Err(e) = client.send_to_phone(&request) {
        log::warn!("could not take over: {}", e.for_user());
    }
}

/// After the live connection opens: acknowledge, take over when `take_over_again`, list the recent conversations and
/// `older_pages` more pages of them, and ping the phone.
pub fn after_connecting(client: &Client, take_over_again: bool, older_pages: usize) {
    let [before, after] = client.timing.take_over_waits;
    if !super::pings::sleep_unless_stopping(client, before) {
        return;
    }
    super::acknowledgements::send_acknowledgements(client);
    if !super::pings::sleep_unless_stopping(client, after) {
        return;
    }
    if take_over_again {
        take_over(client);
    }
    client.spawn(|client| super::pings::ping(client, client.timing.ping_reply));
    crate::account::listing::list_conversations(client, true, older_pages);
}
