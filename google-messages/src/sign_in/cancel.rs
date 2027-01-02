//! Cancelling a pairing attempt, and unpairing this computer (PROTOCOL.md 3.9).

use crate::client::Client;
use crate::client::requests::{PAIRING, PhoneRequest, RequestData, TimeToLive};
use crate::wire::Message;

const CANCEL_PAIRING: i64 = 47;
const UNPAIR: i64 = 46;

/// Cancels the pairing attempt still waiting, if there is one. Sent at most once per attempt, without waiting for an
/// answer.
pub fn cancel_pairing(client: &Client) {
    let Some(attempt_id) = client.sign_in_state().pairing_attempt_id.take() else {
        return;
    };
    let request = PhoneRequest {
        request_id: attempt_id,
        action: CANCEL_PAIRING,
        data: RequestData::None,
        message_kind: PAIRING,
        time_to_live: TimeToLive::Microseconds(super::pairing::PAIRING_TIME_TO_LIVE),
    };
    if let Err(e) = client.send_to_phone(&request) {
        log::warn!("could not cancel the pairing: {}", e.for_user());
    }
}

/// Tells the phone to remove this computer, then deletes the session and the files.
pub fn unpair(client: &Client) {
    // Not paired any more, so that a refusal does not end the helper before `unlink` is answered.
    client
        .paired
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let attempt_id = client.session().pairing_attempt_id.clone();
    if !attempt_id.is_empty() {
        let request = PhoneRequest::new(UNPAIR, Some(Message::new(1).text(1, attempt_id)));
        if let Err(e) = client.send_to_phone(&request) {
            log::warn!("could not unpair on the phone: {}", e.for_user());
        }
    }
    client.forget_account();
}
