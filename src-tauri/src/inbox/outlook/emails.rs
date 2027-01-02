//! What the user does with an Outlook email: reading it, answering it, and opening its attached files.

use std::path::PathBuf;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::super::email::thread::New;
use super::super::email::{attachments, Attachment, Email, Person};
use super::super::store::{Conversation, Message};
use super::sync::email_path;
use super::look::save_thread;
use super::progress::last_progress;
use super::{ACCOUNT, ID};
use crate::microsoft::api::{segment, CallError, Graph};
use crate::microsoft::OUTLOOK;
use crate::{with_db, Db};

/// Marks the emails read in Outlook.
pub fn mark_read(db: &Db, messages: &[Message]) -> Result<(), String> {
    let graph = OUTLOOK.graph(db)?;
    messages.iter().try_for_each(|m| graph.change("PATCH", &email_path(&m.service_id), json!({ "isRead": true })).map(|_| ()))?;
    Ok(())
}

/// Sends `text` as the user's reply to the email `message` of the thread `thread`, to its sender only or to everyone.
pub fn send_reply(app: &AppHandle, thread: &Conversation, message: &Message, text: &str, sender_only: bool) -> Result<(), String> {
    let db = app.state::<Db>();
    let email = message.email.as_ref().ok_or("This message is not an email.")?;
    let graph = OUTLOOK.graph(&db)?;
    graph.change("POST", &format!("{}/reply", email_path(&message.service_id)), reply(email, text, sender_only)?)?;
    // It is sent: when it cannot be shown yet, the next look saves it.
    let run = ACCOUNT.lock().run;
    let progress = with_db(&db, last_progress)?.unwrap_or_default();
    if let Err(e) = save_thread(app, run, &graph, &progress, &thread.address, &New::None) {
        eprintln!("Could not read a sent reply yet: {}", String::from(e));
    }
    Ok(())
}

/// What Graph's reply is sent with: the text alone, to the people the inbox shows it goes to. Graph adds the subject,
/// and names the email it answers.
pub fn reply(to: &Email, text: &str, sender_only: bool) -> Result<Value, String> {
    if to.reply_to.is_empty() {
        return Err("This email has no address to reply to.".into());
    }
    let recipients = |people: &[Person]| people.iter().map(|p| json!({ "emailAddress": { "name": p.name, "address": p.address } })).collect::<Vec<_>>();
    let copied = if sender_only { Vec::new() } else { recipients(&to.reply_all_cc) };
    Ok(json!({ "message": { "toRecipients": recipients(&to.reply_to), "ccRecipients": copied, "body": { "contentType": "text", "content": text } } }))
}

/// Saves the email's attached file in Downloads and shows it in Finder.
pub fn save_attachment(app: &AppHandle, message: &Message, part: &str) -> Result<(), String> {
    let file = attachments::find(message, part)?;
    let content = read(&OUTLOOK.graph(&app.state::<Db>())?, &message.service_id, part)?;
    attachments::save_in_downloads(app, &file.file_name, &content)
}

/// The path of Claude's copy of the email's attached file `index`.
pub fn download(app: &AppHandle, message: &Message, index: usize) -> Result<PathBuf, String> {
    let fetch = |file: &Attachment| Ok(read(&OUTLOOK.graph(&app.state::<Db>())?, &message.service_id, &file.part)?);
    attachments::claude_copy(app, ID, message, index, fetch)
}

/// The content of the file `attachment` attached to the email `message`.
pub fn read(graph: &Graph, message: &str, attachment: &str) -> Result<Vec<u8>, CallError> {
    graph.download(&format!("{}/attachments/{}/$value", email_path(message), segment(attachment)), &[]).map_err(|e| match e {
        CallError::NotFound(_) => CallError::Other("The email no longer has this file.".into()),
        e => e,
    })
}
