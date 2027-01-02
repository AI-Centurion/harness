//! The access token: kept with its lifetime, and refreshed when less than an hour of it is left (PROTOCOL.md 7.4
//! and 7.5).

use super::{Client, now_millis};
use crate::crypto::{RefreshKey, new_uuid};
use crate::transport::addresses::REFRESH_TOKEN;
use crate::wire::{JsonFields, Message};

const HOUR_MILLIS: i64 = 60 * 60 * 1000;
const DAY_MICROS: i64 = 24 * 60 * 60 * 1_000_000;

#[derive(Debug, PartialEq)]
pub enum TokenProblem {
    /// The session is no longer valid.
    SignedOut,
    /// Try again at the next check.
    Failed(String),
}

impl Client {
    /// Keeps a new access token from a reply's token message {1 bytes token, 2 int64 lifetime in microseconds}.
    pub fn keep_token(&self, token: JsonFields) -> Result<(), String> {
        let bytes = token.bytes(1);
        if bytes.is_empty() {
            return Err("Google gave no access token.".into());
        }
        let lifetime = Some(token.int(2)).filter(|l| *l > 0).unwrap_or(DAY_MICROS);
        let mut session = self.session();
        session.access_token = bytes;
        session.access_token_lifetime = lifetime;
        session.access_token_expiry = now_millis() + lifetime / 1000;
        Ok(())
    }

    pub fn refresh_token_if_due(&self) -> Result<(), TokenProblem> {
        if self.session().access_token_expiry - now_millis() >= HOUR_MILLIS {
            return Ok(());
        }
        self.refresh_token()
    }

    fn refresh_token(&self) -> Result<(), TokenProblem> {
        let session = self.session().clone();
        let key = session
            .refresh_key
            .as_ref()
            .ok_or(TokenProblem::SignedOut)
            .and_then(|k| RefreshKey::from_json_web_key(k).map_err(|_| TokenProblem::SignedOut))?;
        let request_id = new_uuid();
        let time = now_millis() * 1000;
        let signature = key.sign(&format!("{request_id}:{time}"));
        let request = Message::new(16)
            .message(1, self.request_header(&request_id))
            .message(2, super::requests::device_address(&session.browser))
            .int(3, time)
            .bytes(4, signature)
            .message(13, Message::new(23).message(9, Message::new(0)))
            .int(16, 2);
        let reply = self
            .post_json(REFRESH_TOKEN, &request)
            .map_err(|e| match e.status {
                401 | 403 | 404 => TokenProblem::SignedOut,
                _ if e.is_signed_out() => TokenProblem::SignedOut,
                _ => TokenProblem::Failed(e.for_user()),
            })?;
        self.keep_token(JsonFields::new(&reply).message(2))
            .map_err(TokenProblem::Failed)?;
        self.save_session();
        Ok(())
    }
}
