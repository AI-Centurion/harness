//! The relay's error answers, and what each means (PROTOCOL.md 2.5).

use serde_json::Value;

use crate::wire::JsonFields;

#[derive(Debug, Clone, PartialEq)]
pub struct RelayError {
    /// The HTTP status; 0 when the relay could not be reached.
    pub status: u16,
    /// Numbered like gRPC status codes.
    pub kind: i64,
    pub message: String,
    /// The relay's own error code in the details, or 0.
    pub relay_code: i64,
    /// Kind 5 came with the detail that says this web client is not paired.
    pub not_paired: bool,
}

const NOT_FOUND_DETAIL: &str =
    "type.googleapis.com/google.internal.communications.instantmessaging.v1.TachyonError";

impl RelayError {
    pub fn unreachable(why: String) -> RelayError {
        RelayError {
            status: 0,
            kind: 0,
            message: why,
            relay_code: 0,
            not_paired: false,
        }
    }

    /// Reads an error answer with `status` and `body`.
    pub fn from_answer(status: u16, body: &[u8]) -> RelayError {
        let parsed: Value = serde_json::from_slice(body).unwrap_or_default();
        let fields = JsonFields::new(&parsed);
        let details = fields.messages(3);
        let relay_code = details
            .iter()
            .map(|d| d.message(2).int(1))
            .find(|code| *code != 0)
            .unwrap_or(0);
        let not_paired = details.iter().any(|d| d.text(1) == NOT_FOUND_DETAIL);
        RelayError {
            status,
            kind: fields.int(1),
            message: fields.text(2),
            relay_code,
            not_paired,
        }
    }

    /// This web client is no longer paired, or the cookies stopped working.
    pub fn is_signed_out(&self) -> bool {
        (self.kind == 5 && self.not_paired) || self.kind == 16
    }

    /// Google wants the bot check.
    pub fn wants_bot_check(&self) -> bool {
        self.kind == 7 && self.relay_code == 49
    }

    /// "The caller does not have permission".
    pub fn is_not_permitted(&self) -> bool {
        self.kind == 7 && self.relay_code == 0
    }

    /// Worth trying again after a moment.
    pub fn is_server_failure(&self) -> bool {
        self.status >= 500
    }

    /// A reason for the user.
    pub fn for_user(&self) -> String {
        if self.status == 0 {
            return self.message.clone();
        }
        format!(
            "Google refused the request ({}): {}",
            self.status,
            if self.message.is_empty() {
                "no reason given"
            } else {
                &self.message
            }
        )
    }
}
