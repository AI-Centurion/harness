//! The GitHub App that tasks running on GitHub get their repository access from (github_actions/app.rs).

use super::*;
use crate::github_actions;

/// The id of the App set up on this Mac; null when there is none.
#[tauri::command(async)]
pub(crate) fn github_app_id(db: State<Db>) -> Result<Option<String>, String> {
    with_db(&db, github_actions::app_id)
}

/// Saves the App's id and `private_key`, the text of the `.pem` file GitHub gives; the key goes in the Keychain.
#[tauri::command(async)]
pub(crate) fn save_github_app(db: State<Db>, app_id: String, private_key: String) -> Result<(), String> {
    with_db(&db, |c| github_actions::save_app(c, &app_id, &private_key))
}

#[tauri::command(async)]
pub(crate) fn remove_github_app(db: State<Db>) -> Result<(), String> {
    with_db(&db, github_actions::forget_app)
}
