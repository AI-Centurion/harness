//! The session the gateway resumes after a dropped connection, so nothing sent meanwhile is lost, and the message that
//! opens each connection.

use serde_json::{json, Value};

use crate::session::Token;

/// What resuming the last session needs.
#[derive(Default)]
pub(super) struct Resume {
    session_id: String,
    url: String,
    pub(super) sequence: Option<i64>,
}

impl Resume {
    /// Where to connect: the session's own address once READY gave one, else `gateway`.
    pub(super) fn url(&self, gateway: &str) -> String {
        if self.url.is_empty() { gateway.into() } else { with_query(&self.url, gateway) }
    }

    /// Resumes the session when there is one to resume, else starts a new one.
    pub(super) fn opening(&self, token: &Token) -> Value {
        match (&self.sequence, self.session_id.is_empty()) {
            (Some(sequence), false) => json!({ "op": 6, "d": { "token": token.secret(), "session_id": self.session_id, "seq": sequence } }),
            _ => identify(token),
        }
    }

    /// Keeps what a dispatch tells about the session: its sequence number, and on READY the session and its address.
    pub(super) fn note(&mut self, payload: &Value) {
        if let Some(s) = payload["s"].as_i64() {
            self.sequence = Some(s);
        }
        if payload["t"] == "READY" {
            self.session_id = payload["d"]["session_id"].as_str().unwrap_or_default().into();
            self.url = payload["d"]["resume_gateway_url"].as_str().unwrap_or_default().into();
        }
    }
}

/// What a user's browser sends to start a session. No presence: the user's own status stays as they set it.
fn identify(token: &Token) -> Value {
    json!({
        "op": 2,
        "d": {
            "token": token.secret(),
            "properties": { "os": "Mac OS X", "browser": "Safari", "device": "", "browser_user_agent": crate::rest::USER_AGENT },
            "compress": false,
        }
    })
}

/// The resume address with the query of the first address, as Discord's resume_gateway_url comes without one.
fn with_query(resume_url: &str, gateway: &str) -> String {
    let query = gateway.split_once('?').map(|(_, q)| q).unwrap_or_default();
    let base = resume_url.trim_end_matches('/');
    if query.is_empty() || resume_url.contains('?') { resume_url.into() } else { format!("{base}/?{query}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resume_address_keeps_the_version_and_encoding() {
        let gateway = "wss://gateway.discord.gg/?v=9&encoding=json";
        assert_eq!(with_query("wss://gateway-us-east1-b.discord.gg", gateway), "wss://gateway-us-east1-b.discord.gg/?v=9&encoding=json");
        assert_eq!(with_query("ws://127.0.0.1:9/?v=9", gateway), "ws://127.0.0.1:9/?v=9");
    }
}
