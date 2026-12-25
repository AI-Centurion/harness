//! Saved accounts: listing, pausing, thresholds, adding and removing.

use super::*;

/// The saved accounts' names and kinds, oldest first; never their tokens or keys.
#[tauri::command(async)]
pub(crate) fn list_claude_accounts(db: State<Db>) -> Result<Vec<accounts::Saved>, String> {
    with_db(&db, accounts::saved)
}

/// Names of the saved Claude accounts that Automatic skips.
#[tauri::command(async)]
pub(crate) fn list_paused_claude_accounts(db: State<Db>) -> Result<Vec<String>, String> {
    with_db(&db, accounts::paused)
}

/// Pauses or resumes a saved account for Automatic. Sessions already running stay on it; new ones skip it.
/// Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn set_claude_account_paused(db: State<Db>, name: String, paused: bool) -> Result<(), String> {
    with_db(&db, |c| accounts::set_paused(c, &name, paused))
}

/// Selects a saved account or the main login for Automatic's new sessions until it reaches its switch threshold; refuses
/// an unknown, paused or at-threshold one. Running sessions stay on their account. Desktop window only: labelled Mac in
/// access.rs.
#[tauri::command(async)]
pub(crate) fn select_claude_account(db: State<Db>, name: String) -> Result<(), String> {
    with_db(&db, |c| accounts::select(c, &name))
}

/// Every Claude account's switch threshold, the main login's included, by name: the percent of a usage window at which
/// Automatic moves a project on to the next account.
#[tauri::command(async)]
pub(crate) fn list_claude_account_thresholds(db: State<Db>) -> Result<HashMap<String, f64>, String> {
    with_db(&db, accounts::all_thresholds)
}

/// Sets a Claude account's switch threshold, kept to 1 to 100 percent. Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn set_claude_account_threshold(db: State<Db>, name: String, percent: f64) -> Result<(), String> {
    with_db(&db, |c| accounts::set_threshold(c, &name, percent))
}

/// Saves the token, or a DeepSeek account's API key, in the Keychain. Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn add_claude_account(db: State<Db>, name: String, kind: accounts::Kind, token: String) -> Result<(), String> {
    with_db(&db, |c| accounts::add(c, &name, kind, &token))
}

/// Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn remove_claude_account(db: State<Db>, name: String) -> Result<(), String> {
    with_db(&db, |c| accounts::remove(c, &name))
}

/// Whether the main account's token for tasks on GitHub is in the Keychain. Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn main_claude_token_saved() -> Result<bool, String> {
    accounts::main_token_saved()
}

/// Saves the main account's token, which tasks on GitHub sign in with. Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn save_main_claude_token(token: String) -> Result<(), String> {
    accounts::save_main_token(&token)
}
