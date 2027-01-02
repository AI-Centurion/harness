//! How one gateway connection ended, and what the helper does next.

use super::socket::Ended;

/// How one connection ended.
pub(super) enum Outcome {
    Stopped,
    SignedOut,
    /// Discord refused in a way no retry mends.
    Fatal(String),
    /// Try again; `fresh`: start a new session rather than resume. `lasted`: whether it was up long enough to count as
    /// working, which starts the waits between tries afresh.
    Retry { why: String, fresh: bool, lasted: bool },
}

/// Close codes after which the session cannot be resumed: invalid sequence, session timed out.
const FRESH_SESSION_CODES: [u16; 2] = [4007, 4009];
/// Authentication failed.
const SIGNED_OUT_CODE: u16 = 4004;
/// Close codes a user account should never see, which no retry mends: invalid API version, invalid intents and the like.
const FATAL_CODES: [u16; 5] = [4010, 4011, 4012, 4013, 4014];

impl Outcome {
    /// A try again that keeps the session, before the connection counted as working.
    pub(super) fn retry(why: impl Into<String>) -> Outcome {
        Outcome::Retry { why: why.into(), fresh: false, lasted: false }
    }

    /// What follows a socket that closed or failed.
    pub(super) fn of(ended: Ended) -> Outcome {
        match ended {
            Ended::Closed(Some(SIGNED_OUT_CODE)) => Outcome::SignedOut,
            Ended::Closed(Some(code)) if FATAL_CODES.contains(&code) => Outcome::Fatal(format!("Discord refused the gateway connection (code {code}).")),
            Ended::Closed(Some(code)) => Outcome::Retry { why: format!("Discord closed the connection (code {code})."), fresh: FRESH_SESSION_CODES.contains(&code), lasted: false },
            Ended::Closed(None) => Outcome::retry("Discord closed the connection."),
            Ended::Failed(why) => Outcome::retry(why),
        }
    }
}
