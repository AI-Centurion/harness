//! The Slack tab: the sign-in's state, signing in and out, and the mentions box.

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
