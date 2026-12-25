//! The Slack tabs in Collaborate: the conversations that called on the user, their messages and images, reading,
//! replying to and ending them (with their Claude), and sending a block of their Claude's conversation. Slack text is the owner's alone:
//! reads are Private and changes Write in access.rs (bringing Claude in, updating it, replying and sending too), so no
//! guest or reader sees them.

use tauri::{AppHandle, State};

use crate::db::{self, SlackMessage, SlackThread};
use crate::{slack, with_db, Db};

/// The open tabs, oldest first.
#[tauri::command(async)]
pub(crate) fn slack_threads(db: State<Db>) -> Result<Vec<SlackThread>, String> {
    with_db(&db, db::open_slack_threads)
}

#[tauri::command(async)]
pub(crate) fn slack_thread_messages(db: State<Db>, id: i64) -> Result<Vec<SlackMessage>, String> {
    with_db(&db, |c| db::slack_messages(c, id))
}

/// Marks the tab's messages read.
#[tauri::command(async)]
pub(crate) fn read_slack_thread(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::read_slack_thread(c, id))
}

/// Ends the tab's Claude, if it runs, and closes the tab; a new mention in its conversation opens it again, without
/// a Claude. If Claude cannot be ended, the tab stays open.
#[tauri::command(async)]
pub(crate) fn end_slack_thread(app: AppHandle, id: i64) -> Result<(), String> {
    slack::end(&app, id)
}

/// Starts the tab's Claude, given every message so far; the user's button, after reading them.
#[tauri::command(async)]
pub(crate) fn bring_claude_into_slack_thread(app: AppHandle, id: i64) -> Result<SlackThread, String> {
    slack::bring_in_claude(&app, id)
}

/// The user's pick of the tab's projects, in place of the triager's: the ones Bring in Claude gives Claude.
#[tauri::command(async)]
pub(crate) fn set_slack_projects(db: State<Db>, id: i64, projects: Vec<String>) -> Result<SlackThread, String> {
    with_db(&db, |c| db::set_slack_projects(c, id, &projects).and_then(|_| db::slack_thread(c, id)))
}

/// Gives the tab's Claude the messages it has not seen.
#[tauri::command(async)]
pub(crate) fn update_slack_claude(app: AppHandle, id: i64) -> Result<SlackThread, String> {
    slack::update_claude(&app, id)
}

/// An image in one of the tab's messages, as a `data:` URL, downloaded from Slack the first time.
#[tauri::command(async)]
pub(crate) fn slack_image(app: AppHandle, id: i64, file: String) -> Result<String, String> {
    slack::image_url(&app, id, &file)
}

/// Reads the tab's new messages from Slack now; the reply box, every few seconds while it has focus.
#[tauri::command(async)]
pub(crate) fn refresh_slack_thread(db: State<Db>, id: i64) -> Result<(), String> {
    slack::refresh_thread(&db, id)
}

/// Posts the user's reply, with the saved images at `images`, where the tab's replies go; the user's Send button.
#[tauri::command(async)]
pub(crate) fn slack_post_reply(app: AppHandle, id: i64, text: String, images: Vec<String>) -> Result<(), String> {
    slack::post_reply(&app, id, &text, &images)
}

/// Posts `text`, a block of the Slack thread Claude's conversation `conversation_id`, as the user, where the thread's
/// replies go; the user's Send to Slack button.
#[tauri::command(async)]
pub(crate) fn send_to_slack(db: State<Db>, conversation_id: i64, text: String) -> Result<(), String> {
    slack::send_to_slack(&db, conversation_id, &text)
}
