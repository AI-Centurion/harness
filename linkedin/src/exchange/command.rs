//! What Harness sends: one JSON command per line on stdin.

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct Command {
    pub request: i64,
    /// sign_in, send, read, download or unlink.
    #[serde(rename = "type")]
    pub kind: String,
    /// sign_in: the sign-in window's LinkedIn cookies, by name.
    pub cookies: BTreeMap<String, String>,
    pub conversation: String,
    /// send: the text.
    pub text: String,
    /// download: the message's ID and service_data.
    pub message_id: String,
    pub service_data: String,
}

/// The request number of a command line that is not a valid command, so that it can still be answered. Neither the
/// line nor serde's message is passed on, as both can hold message text.
pub fn request_of_unreadable(line: &str) -> Option<i64> {
    serde_json::from_str::<serde_json::Value>(line).ok()?["request"].as_i64()
}
