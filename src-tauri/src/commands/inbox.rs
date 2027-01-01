//! The inbox's commands. Other people's messages are the owner's alone: reads are Private and changes Write in
//! access.rs, and linking an account is done at the Mac only.

use tauri::{AppHandle, State};

use crate::inbox::store::{self, Conversation, Message};
use crate::inbox::{draft, whatsapp, MessagingEnabled};
use crate::{with_db, Db};

/// Whether messaging is on for this user (feature_flags.rs).
#[tauri::command(async)]
pub(crate) fn messaging_enabled(enabled: State<MessagingEnabled>) -> bool {
    enabled.0
}

#[tauri::command(async)]
pub(crate) fn whatsapp_status(whatsapp: State<whatsapp::Whatsapp>) -> whatsapp::Status {
    whatsapp.status()
}

/// Shows a code for the phone to scan, in whatsapp_status.
#[tauri::command(async)]
pub(crate) fn link_whatsapp(app: AppHandle) {
    whatsapp::link(&app)
}

#[tauri::command(async)]
pub(crate) fn unlink_whatsapp(app: AppHandle) -> Result<(), String> {
    whatsapp::unlink(&app)
}

/// Every conversation, or none while messaging is off.
#[tauri::command(async)]
pub(crate) fn inbox_conversations(db: State<Db>, enabled: State<MessagingEnabled>) -> Result<Vec<Conversation>, String> {
    if !enabled.0 {
        return Ok(Vec::new());
    }
    with_db(&db, store::conversations)
}

#[tauri::command(async)]
pub(crate) fn inbox_messages(db: State<Db>, conversation: i64) -> Result<Vec<Message>, String> {
    with_db(&db, |c| store::messages(c, conversation, 300))
}

/// The message's photo, voice note or video as a `data:` URL.
#[tauri::command(async)]
pub(crate) fn inbox_attachment(app: AppHandle, db: State<Db>, message: i64) -> Result<String, String> {
    let message = with_db(&db, |c| store::message(c, message))?;
    let conversation = with_db(&db, |c| store::conversation(c, message.conversation))?;
    let bytes = std::fs::read(whatsapp::download(&app, &conversation, &message)?).map_err(|e| e.to_string())?;
    Ok(format!("data:{};base64,{}", message.mime, crate::git::base64(&bytes)))
}

/// Marks the conversation read here and in its service, where the senders may see that it was read.
#[tauri::command(async)]
pub(crate) fn read_inbox_conversation(app: AppHandle, db: State<Db>, conversation: i64) -> Result<(), String> {
    let unread = with_db(&db, |c| store::read(c, conversation))?;
    if unread.is_empty() {
        return Ok(());
    }
    whatsapp::mark_read(&app, &unread)
}

/// Opens the conversation's tab in Collaborate.
#[tauri::command(async)]
pub(crate) fn open_inbox_conversation(db: State<Db>, conversation: i64) -> Result<(), String> {
    with_db(&db, |c| store::set_tab(c, conversation, true))
}

/// Closes the conversation's tab; a new message opens it again.
#[tauri::command(async)]
pub(crate) fn end_inbox_conversation(db: State<Db>, conversation: i64) -> Result<(), String> {
    with_db(&db, |c| store::set_tab(c, conversation, false))
}

#[tauri::command(async)]
pub(crate) fn mute_inbox_conversation(db: State<Db>, conversation: i64, muted: bool) -> Result<(), String> {
    with_db(&db, |c| store::set_muted(c, conversation, muted))
}

/// Sends `text` as the user; the user's Send button.
#[tauri::command(async)]
pub(crate) fn send_inbox_message(app: AppHandle, db: State<Db>, conversation: i64, text: String) -> Result<(), String> {
    let conversation = with_db(&db, |c| store::conversation(c, conversation))?;
    whatsapp::send(&app, &conversation, &text)
}

/// Claude's draft of the next reply, which nothing sends.
#[tauri::command(async)]
pub(crate) fn draft_inbox_reply(app: AppHandle, db: State<Db>, conversation: i64, guidance: String) -> Result<String, String> {
    let (conversation, messages) = with_db(&db, |c| Ok((store::conversation(c, conversation)?, store::messages(c, conversation, 40)?)))?;
    draft::reply(&app, &conversation, &messages, &guidance)
}
