//! The inbox's commands. Other people's messages are the owner's alone: reads are Private and changes Write in
//! access.rs, and linking an account is done at the Mac only.

use tauri::{AppHandle, State};

use crate::inbox::store::{self, Conversation, Message};
use crate::inbox::{draft, google_messages, helper::Status, helper_of, instagram, MessagingEnabled, GOOGLE_MESSAGES, INSTAGRAM, WHATSAPP};
use crate::{with_db, Db};

/// Whether messaging is on for this user (feature_flags.rs).
#[tauri::command(async)]
pub(crate) fn messaging_enabled(enabled: State<MessagingEnabled>) -> bool {
    enabled.0
}

#[tauri::command(async)]
pub(crate) fn whatsapp_status() -> Status {
    WHATSAPP.status()
}

/// Shows a code for the phone to scan, in whatsapp_status.
#[tauri::command(async)]
pub(crate) fn link_whatsapp(app: AppHandle) {
    WHATSAPP.start(&app)
}

#[tauri::command(async)]
pub(crate) fn unlink_whatsapp(app: AppHandle) -> Result<(), String> {
    WHATSAPP.unlink(&app)
}

#[tauri::command(async)]
pub(crate) fn google_messages_status() -> Status {
    GOOGLE_MESSAGES.status()
}

/// Opens Google's sign-in to pair an Android phone; google_messages_status then has the emoji to tap on the phone.
#[tauri::command(async)]
pub(crate) fn link_google_messages(app: AppHandle) {
    google_messages::SIGN_IN.link(&app, &GOOGLE_MESSAGES)
}

#[tauri::command(async)]
pub(crate) fn unlink_google_messages(app: AppHandle) -> Result<(), String> {
    google_messages::SIGN_IN.close(&app);
    GOOGLE_MESSAGES.unlink(&app)
}

#[tauri::command(async)]
pub(crate) fn instagram_status() -> Status {
    INSTAGRAM.status()
}

/// Opens Instagram's sign-in, which links the account; instagram_status has how far it is.
#[tauri::command(async)]
pub(crate) fn link_instagram(app: AppHandle) {
    instagram::SIGN_IN.link(&app, &INSTAGRAM)
}

#[tauri::command(async)]
pub(crate) fn unlink_instagram(app: AppHandle) -> Result<(), String> {
    instagram::SIGN_IN.close(&app);
    INSTAGRAM.unlink(&app)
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
pub(crate) fn inbox_attachment(db: State<Db>, message: i64) -> Result<String, String> {
    let message = with_db(&db, |c| store::message(c, message))?;
    let conversation = with_db(&db, |c| store::conversation(c, message.conversation))?;
    let bytes = std::fs::read(helper_of(&conversation).download(&conversation, &message)?).map_err(|e| e.to_string())?;
    Ok(format!("data:{};base64,{}", message.mime, crate::git::base64(&bytes)))
}

/// Marks the conversation read here and in its service, where the senders may see that it was read.
#[tauri::command(async)]
pub(crate) fn read_inbox_conversation(db: State<Db>, conversation: i64) -> Result<(), String> {
    let unread = with_db(&db, |c| store::read(c, conversation))?;
    if unread.is_empty() {
        return Ok(());
    }
    let conversation = with_db(&db, |c| store::conversation(c, conversation))?;
    helper_of(&conversation).mark_read(&conversation, &unread)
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
pub(crate) fn send_inbox_message(db: State<Db>, conversation: i64, text: String) -> Result<(), String> {
    let conversation = with_db(&db, |c| store::conversation(c, conversation))?;
    helper_of(&conversation).send(&conversation, &text)
}

/// Claude's draft of the next reply, which nothing sends.
#[tauri::command(async)]
pub(crate) fn draft_inbox_reply(app: AppHandle, db: State<Db>, conversation: i64, guidance: String) -> Result<String, String> {
    let (conversation, messages) = with_db(&db, |c| Ok((store::conversation(c, conversation)?, store::messages(c, conversation, 40)?)))?;
    draft::reply(&app, &conversation, &messages, &guidance)
}
