//! What Harness sends: one JSON command per line on stdin (HARNESS-EXCHANGE.md section 3).

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct Command {
    pub request: i64,
    /// sign_in, sign_in_check, send, send_file, read, download or unlink.
    #[serde(rename = "type")]
    pub kind: String,
    /// sign_in: the Google account's cookies, by name.
    pub cookies: BTreeMap<String, String>,
    /// sign_in_check: what the bot check script produced.
    pub result: String,
    pub conversation: String,
    /// send: the text. send_file: the caption, or empty.
    pub text: String,
    /// send_file: the full path of the file to send.
    pub file: String,
    /// send_file: the name the recipient sees; the file's own name when empty.
    pub file_name: String,
    /// send_file: the file's MIME type; found from its name or content when empty.
    pub mime: String,
    /// read: the messages that were unread.
    pub messages: Vec<MessageToMarkRead>,
    /// download: the message's ID and service_data.
    pub message_id: String,
    pub service_data: String,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct MessageToMarkRead {
    pub id: String,
    pub service_data: String,
}

/// What is wrong with unreadable JSON, by kind and place only: serde's own message can quote a value, such as
/// message text or a token.
pub fn json_error_without_values(error: &serde_json::Error) -> String {
    let kind = match error.classify() {
        serde_json::error::Category::Io => "could not be read",
        serde_json::error::Category::Syntax => "is not valid JSON",
        serde_json::error::Category::Data => "has a field of the wrong type",
        serde_json::error::Category::Eof => "ends too early",
    };
    format!(
        "it {kind} (line {}, column {})",
        error.line(),
        error.column()
    )
}

/// The answer to an unreadable command line, when it has a request number to answer.
pub fn unreadable_command_request(line: &str) -> Option<i64> {
    serde_json::from_str::<serde_json::Value>(line).ok()?["request"].as_i64()
}
