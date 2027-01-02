//! A Teams chat in Graph's list of the user's chats, its members, and the name the inbox shows for it.

use serde_json::Value;

use super::messages::{millis, seconds};

/// A one-to-one or group chat, as the list of chats has it. Meeting chats are left out.
#[derive(Debug, PartialEq, Clone)]
pub struct Chat {
    pub id: String,
    pub group: bool,
    /// The name its members gave a group chat; empty for a one-to-one chat, or a group chat nobody named.
    pub topic: String,
    /// When the user last read it in Teams, in seconds since 1970.
    pub read_at: i64,
    /// When its newest message was sent, in milliseconds; 0 for a chat with no message.
    pub last_message_at: i64,
}

/// A person in a chat: their id at Microsoft and their name.
#[derive(Debug, PartialEq, Clone)]
pub struct Member {
    pub id: String,
    pub name: String,
}

/// The chats in an answer to `me/chats`, the newest first.
pub fn list(answer: &Value) -> Vec<Chat> {
    let chats = answer["value"].as_array().into_iter().flatten();
    let kept = chats.filter(|c| c["chatType"] == "oneOnOne" || c["chatType"] == "group");
    let mut chats: Vec<Chat> = kept
        .map(|c| Chat {
            id: text(&c["id"]),
            group: c["chatType"] == "group",
            topic: text(&c["topic"]),
            read_at: seconds(c["viewpoint"]["lastMessageReadDateTime"].as_str().unwrap_or_default()),
            last_message_at: millis(c["lastMessagePreview"]["createdDateTime"].as_str().unwrap_or_default()),
        })
        .filter(|c| !c.id.is_empty())
        .collect();
    chats.sort_by_key(|c| std::cmp::Reverse(c.last_message_at));
    chats
}

/// The people in an answer to `chats/{id}/members`.
pub fn members(answer: &Value) -> Vec<Member> {
    let members = answer["value"].as_array().into_iter().flatten();
    members.map(|m| Member { id: text(&m["userId"]), name: text(&m["displayName"]) }).filter(|m| !m.id.is_empty()).collect()
}

/// A chat's name: its topic, or else the others in it, as "Sam Lee" or "Sam Lee, Priya Patel and 2 others".
pub fn name(chat: &Chat, members: &[Member], me: &str) -> String {
    if !chat.topic.is_empty() {
        return chat.topic.clone();
    }
    let others: Vec<&str> = members.iter().filter(|m| m.id != me && !m.name.is_empty()).map(|m| m.name.as_str()).collect();
    match others.as_slice() {
        [] => String::new(),
        [one] => one.to_string(),
        [one, two] => format!("{one} and {two}"),
        [one, two, three] => format!("{one}, {two} and {three}"),
        [one, two, rest @ ..] => format!("{one}, {two} and {} others", rest.len()),
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}
