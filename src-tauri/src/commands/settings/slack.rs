//! The Slack tab: the sign-in's state, signing in and out, the mentions box, the reaction emoji, the workspace's custom
//! emoji, and the guide to the user's voice.

use std::collections::HashMap;

use super::*;
use crate::slack;

#[tauri::command(async)]
pub(crate) fn slack_status(db: State<Db>) -> Result<slack::Status, String> {
    with_db(&db, slack::status)
}

/// Opens Slack's consent page in the browser and waits, up to five minutes, for the browser to come back. Desktop
/// window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn slack_sign_in(app: AppHandle, db: State<Db>) -> Result<slack::Status, String> {
    slack::sign_in(&app, &db)
}

/// Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn slack_cancel_sign_in() {
    slack::cancel_sign_in()
}

/// Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn slack_sign_out(db: State<Db>) -> Result<slack::Status, String> {
    slack::sign_out(&db)
}

/// Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn set_slack_mentions(db: State<Db>, on: bool) -> Result<(), String> {
    with_db(&db, |c| slack::set_mentions(c, on))
}

/// Saves the emoji that pulls a thread into Harness; returns its name as kept. Desktop window only: labelled Mac in
/// access.rs.
#[tauri::command(async)]
pub(crate) fn set_slack_reaction(db: State<Db>, emoji: String) -> Result<String, String> {
    with_db(&db, |c| slack::set_reaction(c, &emoji))
}

/// How many messages anyone has reacted to with `emoji`, so the user can pick one that is not already in use.
#[tauri::command(async)]
pub(crate) fn slack_reaction_uses(db: State<Db>, emoji: String) -> Result<u64, String> {
    slack::reaction_uses(&db, &emoji)
}

/// The workspace's custom emoji, each name with its image's address; empty when signed out or without `emoji:read`.
#[tauri::command(async)]
pub(crate) fn slack_custom_emoji(db: State<Db>) -> Result<HashMap<String, String>, String> {
    slack::custom_emoji(&db)
}

#[tauri::command(async)]
pub(crate) fn slack_voice(db: State<Db>) -> Result<Option<slack::Voice>, String> {
    with_db(&db, slack::voice)
}

/// Reads the user's messages in public channels and has Claude write the guide; takes a minute or so. Desktop window
/// only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn learn_slack_voice(app: AppHandle) -> Result<slack::Voice, String> {
    slack::learn_voice(&app)
}

/// Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn set_slack_voice(
    db: State<Db>,
    guide: String,
) -> Result<Option<slack::Voice>, String> {
    with_db(&db, |c| slack::edit_voice(c, &guide))
}
