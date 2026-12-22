//! The user messages in an agent's inbox: what was sent to the process it was last started as.

use super::*;

/// One user message sent to an agent.
#[derive(Debug, PartialEq)]
pub struct SentMessage {
    pub text: String,
    /// Each image's bytes.
    pub images: Vec<Vec<u8>>,
}

/// The user messages in agent `handle`'s inbox, oldest first, its first message among them; none without an inbox.
pub fn sent_messages(handle: &str) -> Result<Vec<SentMessage>, String> {
    let inbox = match std::fs::read_to_string(dir(handle)?.join("inbox.jsonl")) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.to_string()),
    };
    let sent = inbox
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["type"] == "user");
    Ok(sent
        .map(|v| sent_message(&v["message"]["content"]))
        .collect())
}

fn sent_message(content: &Value) -> SentMessage {
    use ct_codecs::{Base64, Decoder};
    let blocks = || content.as_array().into_iter().flatten();
    SentMessage {
        text: blocks()
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        images: blocks()
            .filter_map(|b| Base64::decode_to_vec(b["source"]["data"].as_str()?, None).ok())
            .collect(),
    }
}

/// Deletes stopped agent `handle`'s inbox, once its unread messages are kept elsewhere; `start` writes a new one.
pub fn remove_inbox(handle: &str) -> Result<(), String> {
    match std::fs::remove_file(dir(handle)?.join("inbox.jsonl")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}
