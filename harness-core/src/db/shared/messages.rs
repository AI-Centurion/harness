//! The messages posted in a chat.

use super::*;

/// One line of a chat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatMessage {
    pub id: i64,
    pub chat_id: i64,
    /// A guest's public key (base64url), `owner` or `claude`.
    pub author: String,
    pub name: String,
    pub text: String,
    pub at: String,
    /// `message`, `claude` (Claude's answer), `added` (Claude joined) or `vote` (a vote's result).
    pub kind: String,
    /// The result a `vote` line shows.
    pub vote: Option<VoteResult>,
}

/// The author Claude's answers carry.
pub const CLAUDE: &str = "claude";
/// The author the owner's lines carry, from the Mac and from their paired devices alike.
pub const OWNER: &str = "owner";
/// The most messages `chat` returns: the newest.
pub const CHAT_LIMIT: i64 = 500;

/// Adds a line to chat `chat`. An error when the chat has ended.
pub fn post(
    c: &Connection,
    chat: i64,
    author: &str,
    name: &str,
    text: &str,
    kind: &str,
) -> Result<ChatMessage, String> {
    open_chat(c, chat)?;
    c.execute(
        &format!("INSERT INTO chat_messages (chat_id, author, name, text, at, kind) VALUES (?1, ?2, ?3, ?4, {NOW}, ?5)"),
        params![chat, author, name, text, kind],
    )
    .map_err(err)?;
    message(c, c.last_insert_rowid())
}

/// A chat line's columns, with the result of the vote it shows.
pub(super) const MESSAGE: &str =
    "SELECT m.id, m.chat_id, m.author, m.name, m.text, m.at, m.kind, v.result FROM chat_messages m
    LEFT JOIN chat_votes v ON v.id = m.vote_id";

pub fn message(c: &Connection, id: i64) -> Result<ChatMessage, String> {
    c.query_row(&format!("{MESSAGE} WHERE m.id = ?1"), [id], to_message)
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No chat message {id}."))
}

pub(super) fn to_message(r: &rusqlite::Row) -> rusqlite::Result<ChatMessage> {
    let vote = r
        .get::<_, Option<String>>(7)?
        .map(|json| from_json(7, &json))
        .transpose()?;
    Ok(ChatMessage {
        id: r.get(0)?,
        chat_id: r.get(1)?,
        author: r.get(2)?,
        name: r.get(3)?,
        text: r.get(4)?,
        at: r.get(5)?,
        kind: r.get(6)?,
        vote,
    })
}

/// Column `index`'s JSON, read as a `T`.
pub(super) fn from_json<T: serde::de::DeserializeOwned>(
    index: usize,
    json: &str,
) -> rusqlite::Result<T> {
    serde_json::from_str(json).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(e))
    })
}

/// Chat `chat`'s newest `CHAT_LIMIT` messages, oldest first.
pub fn chat(c: &Connection, chat: i64) -> Result<Vec<ChatMessage>, String> {
    let mut stmt = c
        .prepare(&format!(
            "SELECT * FROM ({MESSAGE} WHERE m.chat_id = ?1 ORDER BY m.id DESC LIMIT ?2) ORDER BY 1"
        ))
        .map_err(err)?;
    let rows = stmt
        .query_map(params![chat, CHAT_LIMIT], to_message)
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
