//! The pairing with the phone: the opening, its answer and the emoji, then the closing (PROTOCOL.md 3.5 to 3.7 and
//! section 4).

use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use p256::SecretKey;

use super::failures::pairing_failure;
use super::phone_choice::Candidate;
use super::ukey2::{self, Handshake};
use crate::client::requests::{ORDINARY, PAIRING, PhoneRequest, RequestData, TimeToLive};
use crate::client::{Client, now_millis};
use crate::crypto::pairing_keys::{agree, request_keys};
use crate::crypto::{RequestKeys, new_uuid, random_bytes};
use crate::emoji::pairing_emoji;
use crate::live::PhoneReply;
use crate::transport::BrowserIdentity;
use crate::wire::{Fields, Message};

const START_PAIRING: i64 = 44;
const FINISH_PAIRING: i64 = 45;
pub const PAIRING_TIME_TO_LIVE: i64 = 300_000_000;
const EMOJI_LIST_OFFERED: i64 = 1;
const KEY_VERSION_OFFERED: i64 = 1;
const NAME_ON_THE_PHONE: &str = "Harness";
const NOTICE: &str = "This is an undocumented API. Use or access of undocumented Google APIs without express authorization is prohibited per the Google API Terms of Service (https://developers.google.com/terms).";
const TWO_DAYS_MICROS: i64 = 48 * 60 * 60 * 1_000_000;

/// One attempt to pair, from the opening to the closing.
pub struct PairingAttempt {
    pub attempt_id: String,
    started_at: i64,
    handshake: Handshake,
}

/// The phone answered the opening: the emoji to show, and the keys a confirmed pairing uses.
pub struct OpeningAnswered {
    pub attempt: PairingAttempt,
    pub emoji: &'static str,
    pub keys: RequestKeys,
}

impl PairingAttempt {
    pub fn new() -> PairingAttempt {
        let pairing_key = loop {
            if let Ok(key) = SecretKey::from_slice(&random_bytes::<32>()) {
                break key;
            }
        };
        PairingAttempt {
            attempt_id: new_uuid(),
            started_at: now_millis(),
            handshake: ukey2::start(pairing_key, random_bytes()),
        }
    }

    fn container(&self, ukey2_message: &[u8]) -> Message {
        let browser = Message::new(6)
            .text(1, BrowserIdentity::default().user_agent)
            .int(2, 1)
            .text(3, NAME_ON_THE_PHONE)
            .int(6, 2);
        Message::new(8)
            .text(1, self.attempt_id.clone())
            .message(2, browser)
            .int(3, self.started_at)
            .bytes(4, ukey2_message.to_vec())
    }

    fn request(&self, action: i64, container: Message, message_kind: i64) -> PhoneRequest {
        PhoneRequest {
            request_id: new_uuid(),
            action,
            data: RequestData::Unencrypted(container.to_binary()),
            message_kind,
            time_to_live: TimeToLive::Microseconds(PAIRING_TIME_TO_LIVE),
        }
    }
}

/// Sends the opening to `phone` and works out the emoji from its answer. On failure the attempt is cancelled.
pub fn send_opening(
    client: &Client,
    attempt: PairingAttempt,
    phone: &Candidate,
) -> Result<OpeningAnswered, String> {
    let container = attempt
        .container(&attempt.handshake.opening)
        .int(5, EMOJI_LIST_OFFERED)
        .int(6, KEY_VERSION_OFFERED);
    let request = attempt.request(START_PAIRING, container, PAIRING);
    client.sign_in_state().pairing_attempt_id = Some(attempt.attempt_id.clone());
    let answer = wait_for_answer(client, request, Some(client.timing.pairing_answer)).map_err(
        |why| match why {
            Waited::TimedOut => not_answering(phone, now_millis() * 1000),
            Waited::Failed(why) => why,
        },
    );
    let opened = answer.and_then(|answer| read_opening_answer(&attempt, &answer));
    match opened {
        Ok((emoji, keys)) => Ok(OpeningAnswered {
            attempt,
            emoji,
            keys,
        }),
        Err(why) => {
            super::cancel::cancel_pairing(client);
            Err(why)
        }
    }
}

fn not_answering(phone: &Candidate, now: i64) -> String {
    let mut why =
        "Your phone did not answer. Open Google Messages on it and try again.".to_string();
    if phone.last_seen != 0 && now - phone.last_seen > TWO_DAYS_MICROS {
        why.push_str(" Google has not seen the phone for over two days.");
    }
    why
}

fn read_opening_answer(
    attempt: &PairingAttempt,
    answer: &Fields,
) -> Result<(&'static str, RequestKeys), String> {
    if answer.int(1) != 0 || answer.int(2) != 0 {
        return Err(pairing_failure(answer.int(2)));
    }
    let phone_message = answer.bytes(5);
    let phone_key = ukey2::phone_public_key(&phone_message)?;
    let agreed = agree(
        &attempt.handshake.pairing_key,
        &phone_key,
        &attempt.handshake.opening,
        &phone_message,
    );
    let emoji = pairing_emoji(&agreed.authentication, answer.int(6))?;
    let keys = request_keys(&agreed.next_step, answer.int(7))?;
    Ok((emoji, keys))
}

/// Sends the closing and waits, with no limit of its own, for the user to tap the emoji on the phone.
pub fn send_closing(client: &Client, attempt: &PairingAttempt) -> Result<(), String> {
    let container = attempt
        .container(&attempt.handshake.closing)
        .text(8, NOTICE);
    let request = attempt.request(FINISH_PAIRING, container, ORDINARY);
    let answer = wait_for_answer(client, request, None).map_err(|why| match why {
        Waited::TimedOut => "The sign-in was cancelled.".to_string(),
        Waited::Failed(why) => why,
    })?;
    if answer.int(1) != 0 || answer.int(2) != 0 {
        return Err(pairing_failure(answer.int(2)));
    }
    Ok(())
}

enum Waited {
    TimedOut,
    Failed(String),
}

/// Sends `request` and waits up to `limit` for the phone's unencrypted answer. Waits on across reconnections, and
/// stops when the helper stops.
fn wait_for_answer(
    client: &Client,
    request: PhoneRequest,
    limit: Option<Duration>,
) -> Result<Fields, Waited> {
    let mut replies = client.live.expect_reply(&request.request_id);
    if let Err(e) = client.send_to_phone(&request) {
        client.live.forget_reply(&request.request_id);
        return Err(Waited::Failed(e.for_user()));
    }
    let until = limit.map(|limit| std::time::Instant::now() + limit);
    let step = Duration::from_millis(200);
    let reply: PhoneReply = loop {
        if client.is_stopping() || until.is_some_and(|until| std::time::Instant::now() >= until) {
            client.live.forget_reply(&request.request_id);
            return Err(Waited::TimedOut);
        }
        match replies.recv_timeout(step) {
            Ok(reply) => break reply,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                replies = client.live.expect_reply(&request.request_id)
            }
        }
    };
    Fields::parse(&reply.unencrypted)
        .map_err(|_| Waited::Failed("The phone's answer to the pairing was not understood.".into()))
}
