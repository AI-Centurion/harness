//! What the user does with an email: reading it, answering it, and opening its attached files.

use std::path::PathBuf;

use ct_codecs::{Base64UrlSafeNoPadding, Encoder};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use super::super::store::{self, Message};
use super::account::account;
use super::sync::New;
use super::{attachments, last_progress, reply, save_thread, ID, MESSAGES};
use crate::commands::settings::data_dir;
use crate::google::{self, copies::free_path};
use crate::{with_db, Db};

/// Marks the emails read in Gmail.
pub fn mark_read(db: &Db, messages: &[Message]) -> Result<(), String> {
    let ids: Vec<&str> = messages.iter().map(|m| m.service_id.as_str()).collect();
    google::GMAIL.google(db)?.change("POST", &format!("{MESSAGES}/batchModify"), json!({ "ids": ids, "removeLabelIds": ["UNREAD"] }))?;
    Ok(())
}

/// Sends `text` as the user's reply to the email `message`, to its sender only or to everyone.
pub fn send_reply(app: &AppHandle, message: i64, text: &str, sender_only: bool) -> Result<(), String> {
    let db = app.state::<Db>();
    let message = with_db(&db, |c| store::message(c, message))?;
    let thread = with_db(&db, |c| store::conversation(c, message.conversation))?.address;
    let email = reply::write(message.email.as_ref().ok_or("This message is not an email.")?, text, sender_only)?;
    let google = google::GMAIL.google(&db)?;
    google.change("POST", &format!("{MESSAGES}/send"), sending(&email, &thread)?)?;
    // It is sent: when it cannot be shown yet, the next look saves it.
    let run = account().run;
    let own = with_db(&db, last_progress)?.unwrap_or_default().own_addresses;
    if let Err(e) = save_thread(app, run, &google, &own, &thread, &New::None) {
        eprintln!("Could not read a sent reply yet: {}", String::from(e));
    }
    Ok(())
}

pub(super) fn sending(email: &str, thread: &str) -> Result<Value, String> {
    let raw = Base64UrlSafeNoPadding::encode_to_string(email).map_err(|e| e.to_string())?;
    Ok(json!({ "raw": raw, "threadId": thread }))
}

/// Saves the email's attached file in Downloads and shows it in Finder.
pub fn save_attachment(app: &AppHandle, message: i64, part: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    let message = with_db(&db, |c| store::message(c, message))?;
    let email = message.email.as_ref().ok_or("This message is not an email.")?;
    let file = email.attachments.iter().find(|a| a.part == part).ok_or("The email has no such file.")?;
    let content = attachments::read(&google::GMAIL.google(&db)?, &message.service_id, part)?;
    let path = free_path(&app.path().download_dir().map_err(|e| e.to_string())?, &file.file_name);
    std::fs::write(&path, content).map_err(|e| format!("Could not save the file: {e}"))?;
    attachments::mark_as_downloaded(&path);
    app.opener().reveal_item_in_dir(&path).map_err(|e| format!("Saved as {}, which Finder could not show: {e}", path.display()))
}

/// The path of Claude's copy of the email's attached file `index`.
pub fn download(app: &AppHandle, message: &Message, index: usize) -> Result<PathBuf, String> {
    let file = message.email.as_ref().and_then(|e| e.attachments.get(index)).ok_or("The email has no such file.")?;
    let path = attachments::copy_path(&data_dir(app)?.join(ID), &message.service_id, &file.part, &file.file_name);
    if !path.exists() {
        let content = attachments::read(&google::GMAIL.google(&app.state::<Db>())?, &message.service_id, &file.part)?;
        std::fs::create_dir_all(path.parent().ok_or("No folder for the file.")?).map_err(|e| e.to_string())?;
        std::fs::write(&path, content).map_err(|e| e.to_string())?;
    }
    Ok(path)
}
