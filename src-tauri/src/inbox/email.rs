//! What an email has beyond a chat message, kept with it in the inbox's tables.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Person {
    /// Empty when the email gave none.
    pub name: String,
    pub address: String,
    /// Whether it is the user, by any of the addresses they send from.
    pub me: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Attachment {
    /// Which part of the email it is.
    pub part: String,
    pub file_name: String,
    pub size: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Email {
    pub subject: String,
    /// Everyone it went to, those copied in too.
    pub recipients: Vec<Person>,
    /// The earlier emails quoted under its text.
    pub quoted: String,
    pub attachments: Vec<Attachment>,
    /// Who a reply goes to, and who else a reply to all is copied to. Never the user, unless they wrote to themselves.
    pub reply_to: Vec<Person>,
    pub reply_all_cc: Vec<Person>,
    /// Its own Message-ID header, and those of the emails before it, for a reply to name.
    pub message_id: String,
    pub references: String,
}
