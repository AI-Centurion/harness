//! What the user does with an email: reading it, answering it, and opening its attached files.

use std::path::PathBuf;

use ct_codecs::{Base64UrlSafeNoPadding, Encoder};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::super::email::attachments;
use super::super::email::thread::New;
use super::super::store::{Conversation, Message};
use super::{attachments as gmail_attachments, last_progress, reply, save_thread, ACCOUNT, ID, MESSAGES};
use crate::google;
use crate::{with_db, Db};

/// Marks the emails read in Gmail.
pub fn mark_read(db: &Db, messages: &[Message]) -> Result<(), String> {
    let ids: Vec<&str> = messages.iter().map(|m| m.service_id.as_str()).collect();
    google::GMAIL.google(db)?.change("POST", &format!("{MESSAGES}/batchModify"), json!({ "ids": ids, "removeLabelIds": ["UNREAD"] }))?;
    Ok(())
}

/// Sends `text` as the user's reply to the email `message` of the thread `thread`, to its sender only or to everyone.
pub fn send_reply(app: &AppHandle, thread: &Conversation, message: &Message, text: &str, sender_only: bool) -> Result<(), String> {
    let db = app.state::<Db>();
    let email = reply::write(message.email.as_ref().ok_or("This message is not an email.")?, text, sender_only)?;
    let google = google::GMAIL.google(&db)?;
    google.change("POST", &format!("{MESSAGES}/send"), sending(&email, &thread.address)?)?;
    // It is sent: when it cannot be shown yet, the next look saves it.
    let run = ACCOUNT.lock().run;
    let own = with_db(&db, last_progress)?.unwrap_or_default().own_addresses;
    if let Err(e) = save_thread(app, run, &google, &own, &thread.address, &New::None) {
        eprintln!("Could not read a sent reply yet: {}", String::from(e));
    }
    Ok(())
}

pub(super) fn sending(email: &str, thread: &str) -> Result<Value, String> {
    let raw = Base64UrlSafeNoPadding::encode_to_string(email).map_err(|e| e.to_string())?;
    Ok(json!({ "raw": raw, "threadId": thread }))
}

/// Saves the email's attached file in Downloads and shows it in Finder.
pub fn save_attachment(app: &AppHandle, message: &Message, part: &str) -> Result<(), String> {
    let file = attachments::find(message, part)?;
    let content = gmail_attachments::read(&google::GMAIL.google(&app.state::<Db>())?, &message.service_id, part)?;
    attachments::save_in_downloads(app, &file.file_name, &content)
}

/// The path of Claude's copy of the email's attached file `index`.
pub fn download(app: &AppHandle, message: &Message, index: usize) -> Result<PathBuf, String> {
    let read = |file: &super::super::email::Attachment| Ok(gmail_attachments::read(&google::GMAIL.google(&app.state::<Db>())?, &message.service_id, &file.part)?);
    attachments::claude_copy(app, ID, message, index, read)
}
