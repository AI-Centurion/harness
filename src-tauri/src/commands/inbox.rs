//! The inbox's commands. Other people's messages are the owner's alone: reads are Private and changes Write in
//! access.rs, and linking an account is done at the Mac only.

use ct_codecs::Decoder;
use tauri::{AppHandle, Manager, State};

use crate::inbox::store::{self, Conversation, Message};
use crate::inbox::gmail::{self, TabEmails};
use crate::inbox::outgoing_files::{self, OutgoingFiles};
use crate::inbox::telegram::{self, ApiCredentials};
use crate::inbox::{account_of, claude, discord, google_messages, helper::Status, instagram, linkedin, messenger, teams, MessagingEnabled, whatsapp, DISCORD, GOOGLE_MESSAGES, INSTAGRAM, LINKEDIN, MESSENGER, TELEGRAM, WHATSAPP};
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
    claude::end_all(&app, whatsapp::WHATSAPP.id)?;
    WHATSAPP.unlink(&app.state::<Db>())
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
    claude::end_all(&app, google_messages::GOOGLE_MESSAGES.id)?;
    GOOGLE_MESSAGES.unlink(&app.state::<Db>())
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
    claude::end_all(&app, instagram::INSTAGRAM.id)?;
    INSTAGRAM.unlink(&app.state::<Db>())
}

#[tauri::command(async)]
pub(crate) fn messenger_status() -> Status {
    MESSENGER.status()
}

/// Opens Facebook's sign-in, which links the account; messenger_status has how far it is.
#[tauri::command(async)]
pub(crate) fn link_messenger(app: AppHandle) {
    messenger::SIGN_IN.link(&app, &MESSENGER)
}

#[tauri::command(async)]
pub(crate) fn unlink_messenger(app: AppHandle) -> Result<(), String> {
    messenger::SIGN_IN.close(&app);
    claude::end_all(&app, messenger::MESSENGER.id)?;
    MESSENGER.unlink(&app.state::<Db>())
}

#[tauri::command(async)]
pub(crate) fn telegram_status() -> Status {
    TELEGRAM.status()
}

/// Shows a QR login link for the phone to scan, in telegram_status, once the API ID and API hash are saved.
#[tauri::command(async)]
pub(crate) fn link_telegram(app: AppHandle) {
    TELEGRAM.start(&app)
}

/// Signs Harness out of the Telegram account, or cancels signing in.
#[tauri::command(async)]
pub(crate) fn unlink_telegram(app: AppHandle) -> Result<(), String> {
    claude::end_all(&app, telegram::TELEGRAM.id)?;
    TELEGRAM.unlink(&app.state::<Db>())
}

/// The account's two-step password, while telegram_status asks for it.
#[tauri::command(async)]
pub(crate) fn submit_telegram_password(password: String) -> Result<(), String> {
    telegram::submit_password(&TELEGRAM, &password)
}

#[tauri::command(async)]
pub(crate) fn telegram_api_credentials(db: State<Db>) -> ApiCredentials {
    telegram::api_credentials(&db)
}

/// Saves the API ID and API hash from my.telegram.org; an empty `api_hash` keeps the saved one.
#[tauri::command(async)]
pub(crate) fn save_telegram_api_credentials(db: State<Db>, api_id: String, api_hash: String) -> Result<(), String> {
    telegram::save_api_credentials(&db, &api_id, &api_hash)
}

#[tauri::command(async)]
pub(crate) fn discord_status() -> Status {
    DISCORD.status()
}

/// Opens Discord's sign-in, which links the account once it shows the user's messages; discord_status has how far it is.
#[tauri::command(async)]
pub(crate) fn link_discord(app: AppHandle) {
    discord::SIGN_IN.link(&app, &DISCORD)
}

/// Signs Harness's sign-in out of Discord, erases it, and deletes Harness's copy of the account's messages; or cancels
/// signing in.
#[tauri::command(async)]
pub(crate) fn unlink_discord(app: AppHandle) -> Result<(), String> {
    discord::SIGN_IN.close(&app);
    claude::end_all(&app, discord::DISCORD.id)?;
    DISCORD.unlink(&app.state::<Db>())
}

#[tauri::command(async)]
pub(crate) fn linkedin_status() -> Status {
    LINKEDIN.status()
}

/// Opens LinkedIn's sign-in, which links the account; linkedin_status has how far it is.
#[tauri::command(async)]
pub(crate) fn link_linkedin(app: AppHandle) {
    linkedin::SIGN_IN.link(&app, &LINKEDIN)
}

#[tauri::command(async)]
pub(crate) fn unlink_linkedin(app: AppHandle) -> Result<(), String> {
    linkedin::SIGN_IN.close(&app);
    claude::end_all(&app, linkedin::LINKEDIN.id)?;
    LINKEDIN.unlink(&app.state::<Db>())
}

#[tauri::command(async)]
pub(crate) fn gmail_status() -> Status {
    gmail::status()
}

/// Opens Google's sign-in in the browser; gmail_status has how far it is.
#[tauri::command(async)]
pub(crate) fn link_gmail(app: AppHandle) -> Result<(), String> {
    gmail::link(&app)
}

#[tauri::command(async)]
pub(crate) fn unlink_gmail(app: AppHandle) -> Result<(), String> {
    gmail::unlink(&app)
}

/// Which new emails open a tab in Collaborate.
#[tauri::command(async)]
pub(crate) fn gmail_tab_emails(db: State<Db>) -> Result<TabEmails, String> {
    gmail::tab_emails(&db)
}

#[tauri::command(async)]
pub(crate) fn set_gmail_tab_emails(db: State<Db>, emails: TabEmails) -> Result<(), String> {
    gmail::set_tab_emails(&db, emails)
}

#[tauri::command(async)]
pub(crate) fn teams_status() -> Status {
    teams::status()
}

/// Opens Microsoft's sign-in in the browser; teams_status has how far it is.
#[tauri::command(async)]
pub(crate) fn link_teams(app: AppHandle) -> Result<(), String> {
    teams::link(&app)
}

/// Cancels a sign-in that waits; else disconnects and deletes Harness's copy of the chats.
#[tauri::command(async)]
pub(crate) fn unlink_teams(app: AppHandle) -> Result<(), String> {
    teams::unlink(&app)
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
    let file = account_of(&conversation).download(&app, &conversation, &message, 0)?;
    let bytes = std::fs::read(&file.path).map_err(|e| e.to_string())?;
    Ok(format!("data:{};base64,{}", file.mime, crate::git::base64(&bytes)))
}

/// Marks the conversation read here and in its service, where the senders may see that it was read.
#[tauri::command(async)]
pub(crate) fn read_inbox_conversation(app: AppHandle, db: State<Db>, conversation: i64) -> Result<(), String> {
    let unread = with_db(&db, |c| store::read(c, conversation))?;
    if unread.is_empty() {
        return Ok(());
    }
    let conversation = with_db(&db, |c| store::conversation(c, conversation))?;
    account_of(&conversation).mark_read(&app, &conversation, &unread)
}

/// Opens the conversation's tab in Collaborate.
#[tauri::command(async)]
pub(crate) fn open_inbox_conversation(db: State<Db>, conversation: i64) -> Result<(), String> {
    with_db(&db, |c| store::set_tab(c, conversation, true))
}

/// Ends the conversation's Claude, if it runs, and closes its tab; a new message opens the tab again, without a Claude.
/// If Claude cannot be ended, the tab stays open.
#[tauri::command(async)]
pub(crate) fn end_inbox_conversation(app: AppHandle, conversation: i64) -> Result<(), String> {
    claude::end_then(&app, conversation, |c| store::set_tab(c, conversation, false))
}

/// Muting closes the tab too, so it ends the conversation's Claude as End does.
#[tauri::command(async)]
pub(crate) fn mute_inbox_conversation(app: AppHandle, db: State<Db>, conversation: i64, muted: bool) -> Result<(), String> {
    if muted {
        return claude::end_then(&app, conversation, |c| store::set_muted(c, conversation, true));
    }
    with_db(&db, |c| store::set_muted(c, conversation, muted))
}

/// Sends `text` as the user; the user's Send button.
#[tauri::command(async)]
pub(crate) fn send_inbox_message(app: AppHandle, db: State<Db>, conversation: i64, text: String) -> Result<(), String> {
    let conversation = with_db(&db, |c| store::conversation(c, conversation))?;
    account_of(&conversation).send(&app, &conversation, &text)
}

/// The largest file a text chat sends, in bytes; a larger one is not added to the reply.
#[tauri::command(async)]
pub(crate) fn largest_outgoing_file() -> u64 {
    outgoing_files::LARGEST_FILE
}

/// Starts saving a file attached to a reply, of `size` bytes, which the recipient sees as `name`; its id. The bytes follow
/// in `add_outgoing_file_part`.
#[tauri::command(async)]
pub(crate) fn new_outgoing_file(files: State<OutgoingFiles>, name: String, size: u64) -> Result<String, String> {
    files.create(&name, size)
}

/// Adds `part`, base64, to the attached file `file`, at byte `offset`.
#[tauri::command(async)]
pub(crate) fn add_outgoing_file_part(files: State<OutgoingFiles>, file: String, offset: u64, part: String) -> Result<(), String> {
    let bytes = ct_codecs::Base64::decode_to_vec(&part, None).map_err(|_| "The part is not base64.".to_string())?;
    files.add_part(&file, offset, &bytes)
}

/// Deletes the attached file `file`; the user removed it from the reply.
#[tauri::command(async)]
pub(crate) fn remove_outgoing_file(files: State<OutgoingFiles>, file: String) {
    files.remove(&file)
}

/// Sends the attached file `file` as a message of its own, then deletes it; the user's Send button, once for each file.
#[tauri::command(async)]
pub(crate) fn send_inbox_file(db: State<Db>, files: State<OutgoingFiles>, conversation: i64, file: String) -> Result<(), String> {
    let conversation = with_db(&db, |c| store::conversation(c, conversation))?;
    let (path, name) = files.ready(&file)?;
    account_of(&conversation).send_file(&conversation, &path, &name)?;
    files.remove(&file);
    Ok(())
}

/// Replies to the email `message` as the user, to its sender only or to everyone it went to; the user's Send button.
#[tauri::command(async)]
pub(crate) fn send_email_reply(app: AppHandle, message: i64, text: String, sender_only: bool) -> Result<(), String> {
    gmail::send_reply(&app, message, &text, sender_only)
}

/// Saves a file attached to the email `message` in Downloads and shows it in Finder.
#[tauri::command(async)]
pub(crate) fn save_email_attachment(app: AppHandle, message: i64, part: String) -> Result<(), String> {
    gmail::save_attachment(&app, message, &part)
}

/// Starts the conversation's Claude, given its messages so far; the user's button, after reading them.
#[tauri::command(async)]
pub(crate) fn bring_claude_into_inbox_conversation(app: AppHandle, conversation: i64) -> Result<Conversation, String> {
    claude::bring_in(&app, conversation)
}

/// Gives the conversation's Claude the messages it has not seen.
#[tauri::command(async)]
pub(crate) fn update_inbox_claude(app: AppHandle, conversation: i64) -> Result<Conversation, String> {
    claude::update(&app, conversation)
}

/// The user's pick of the projects the conversation is about: the ones Bring in Claude gives Claude.
#[tauri::command(async)]
pub(crate) fn set_inbox_projects(db: State<Db>, conversation: i64, projects: Vec<String>) -> Result<Conversation, String> {
    with_db(&db, |c| store::set_projects(c, conversation, &projects).and_then(|_| store::conversation(c, conversation)))
}
