//! Sending the user's text to a chat: only the user's Send button calls this.

use serde_json::json;
use tauri::{AppHandle, Manager};

use super::super::store::{self, Conversation, Update};
use super::account::{account, save};
use super::messages;
use super::updates::message_update;
use super::ID;
use crate::microsoft;
use crate::oauth::encode;
use crate::Db;

/// Sends `text` as plain text, and saves the message Graph answers with, so that it shows before the next look.
pub fn send(app: &AppHandle, to: &Conversation, text: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    let me = microsoft::TEAMS.account(&db)?.ok_or("Microsoft Teams is not connected.")?;
    let graph = microsoft::TEAMS.graph(&db)?;
    let sent = graph.post(&format!("chats/{}/messages", encode(&to.address)), json!({ "body": { "contentType": "text", "content": text } }))?;
    let Some(read) = messages::read(&sent, &me.user_id) else { return Ok(()) };
    let update = Update { messages: vec![message_update(&to.address, true, read)], history: true, ..Update::default() };
    let run = account().run;
    save(app, run, |c| store::save(c, ID, &update))
}
