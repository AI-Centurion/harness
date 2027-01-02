//! Requests to the phone through the relay, and waiting for its replies (PROTOCOL.md 8.1 and 8.3).

use std::sync::atomic::Ordering;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Instant;

use super::Client;
use crate::crypto::{new_uuid, payload};
use crate::live::PhoneReply;
use crate::session::DeviceAddress;
use crate::transport::RelayError;
use crate::transport::addresses::SEND_MESSAGE;
use crate::wire::{FieldValue, Fields, Message};

/// Message kinds of a request: 2 for ordinary ones.
pub const ORDINARY: i64 = 2;
/// For the pairing opening and cancel.
pub const PAIRING: i64 = 20;
/// For the first conversation listing after connecting.
pub const FIRST_LISTING: i64 = 16;

pub struct PhoneRequest {
    pub request_id: String,
    pub action: i64,
    pub data: RequestData,
    pub message_kind: i64,
    pub time_to_live: TimeToLive,
}

pub enum RequestData {
    None,
    /// Only the pairing messages.
    Unencrypted(Vec<u8>),
    Encrypted(Message),
}

pub enum TimeToLive {
    AccessTokenLifetime,
    Microseconds(i64),
    /// Only the take-over request.
    Unset,
}

impl PhoneRequest {
    /// An ordinary encrypted request with a new request ID.
    pub fn new(action: i64, body: Option<Message>) -> PhoneRequest {
        let data = body
            .map(RequestData::Encrypted)
            .unwrap_or(RequestData::None);
        PhoneRequest {
            request_id: new_uuid(),
            action,
            data,
            message_kind: ORDINARY,
            time_to_live: TimeToLive::AccessTokenLifetime,
        }
    }
}

/// The web app version every request header carries (PROTOCOL.md 3.3).
pub fn web_app_version() -> Message {
    Message::new(9)
        .int(3, 2026)
        .int(4, 9)
        .int(5, 2)
        .int(7, 4)
        .int(9, 6)
}

/// The request header (PROTOCOL.md 3.3) of a Google-account client.
pub fn request_header(request_id: &str, access_token: Vec<u8>) -> Message {
    Message::new(7)
        .text(1, request_id)
        .text(3, "GDitto")
        .bytes(6, access_token)
        .message(7, web_app_version())
}

pub fn device_address(address: &DeviceAddress) -> Message {
    Message::new(3)
        .int(1, address.user_number)
        .text(2, address.source_id.clone())
        .text(3, address.network.clone())
}

impl Client {
    /// The request header (PROTOCOL.md 3.3) with `request_id` and the current access token.
    pub fn request_header(&self, request_id: &str) -> Message {
        request_header(request_id, self.session().access_token.clone())
    }

    /// Posts `request` to the phone. Signs out when the relay says this client is no longer paired.
    pub fn send_to_phone(&self, request: &PhoneRequest) -> Result<(), RelayError> {
        let envelope = self.envelope(request);
        match self.post_json(SEND_MESSAGE, &envelope) {
            Ok(_) => {
                self.live.permission_errors.store(0, Ordering::SeqCst);
                Ok(())
            }
            Err(error) => {
                let refused_in_a_row = if error.is_not_permitted() {
                    self.live.permission_errors.fetch_add(1, Ordering::SeqCst) + 1
                } else {
                    0
                };
                if self.paired.load(Ordering::SeqCst)
                    && (error.is_signed_out() || refused_in_a_row >= 3)
                {
                    self.signed_out(
                        "Google Messages no longer accepts this computer. Sign in again.",
                    );
                }
                Err(error)
            }
        }
    }

    fn envelope(&self, request: &PhoneRequest) -> Message {
        let session = self.session().clone();
        let running = self.live.running_session_id();
        let session_id = if running.is_empty() {
            session.session_id.clone()
        } else {
            running
        };
        let mut inner = Message::new(6)
            .text(1, request.request_id.clone())
            .int(2, request.action)
            .text(6, session_id);
        match &request.data {
            RequestData::None => {}
            RequestData::Unencrypted(bytes) => inner = inner.bytes(3, bytes.clone()),
            RequestData::Encrypted(body) => {
                inner = inner.bytes(
                    5,
                    payload::encrypt(&session.request_keys(), &body.to_binary()),
                )
            }
        }
        let kind = Message::new(2)
            .message(1, Message::new(0))
            .int(2, request.message_kind);
        let routing = Message::new(23)
            .text(1, request.request_id.clone())
            .int(2, 19)
            .bytes(12, inner.to_binary())
            .message(23, kind);
        let identity = Message::new(7)
            .text(1, request.request_id.clone())
            .bytes(6, session.access_token.clone())
            .message(7, web_app_version());
        let mut envelope = Message::new(9)
            .message(1, device_address(&session.phone))
            .message(2, routing)
            .message(3, identity);
        match request.time_to_live {
            TimeToLive::AccessTokenLifetime => {
                envelope = envelope.int(5, session.access_token_lifetime)
            }
            TimeToLive::Microseconds(n) => envelope = envelope.int(5, n),
            TimeToLive::Unset => {}
        }
        envelope.with(
            9,
            FieldValue::List(vec![FieldValue::TextBinaryInJson(session.destination_id)]),
        )
    }

    /// Sends `request` and waits for the phone's reply. `asked_by_user`: a request the user made, which pings the
    /// phone when it is slow to find out sooner whether it is there.
    pub fn ask_phone_for(
        &self,
        request: PhoneRequest,
        asked_by_user: bool,
    ) -> Result<PhoneReply, String> {
        let replies = self.live.expect_reply(&request.request_id);
        let sent = self.send_to_phone(&request);
        if let Err(e) = sent {
            self.live.forget_reply(&request.request_id);
            return Err(e.for_user());
        }
        let started = Instant::now();
        let mut pinged = !asked_by_user;
        loop {
            let left = self.timing.phone_reply.saturating_sub(started.elapsed());
            let wait = if pinged {
                left
            } else {
                left.min(self.timing.slow_reply)
            };
            match replies.recv_timeout(wait) {
                Ok(reply) => return Ok(reply),
                Err(RecvTimeoutError::Timeout) if !pinged => {
                    pinged = true;
                    crate::live::pings::ping_for_slow_request(self);
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.live.forget_reply(&request.request_id);
                    return Err("The phone is not responding.".into());
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("The connection to Google Messages closed.".into());
                }
            }
        }
    }

    /// Sends an ordinary request with `body` and gives the phone's decrypted reply.
    pub fn ask_phone(
        &self,
        action: i64,
        body: Option<Message>,
        asked_by_user: bool,
    ) -> Result<Fields, String> {
        let reply = self.ask_phone_for(PhoneRequest::new(action, body), asked_by_user)?;
        Fields::parse(&reply.decrypted)
    }
}
