//! The GitHub App that tasks running on GitHub get their repository access from (github_actions/app.rs), and the Claude
//! token their Claude signs in with.

use std::path::Path;

use super::*;
use crate::github_actions::{self, SecretResult};
use harness_core::global_metrics::repos_of;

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

#[derive(serde::Serialize)]
pub(crate) struct ProjectRepository {
    /// `owner/name`, lower case.
    name: String,
    folder: String,
}

/// The repositories of the projects the user sees, by name, from their `origin` remotes.
#[tauri::command(async)]
pub(crate) fn project_repositories(db: State<Db>) -> Result<Vec<ProjectRepository>, String> {
    let projects = with_db(&db, |c| db::visible_projects(c, false))?;
    let folders: Vec<String> = projects.into_iter().flat_map(|p| p.project_contexts).map(|f| f.path).collect();
    Ok(repos_of(&folders).into_iter().map(|(name, folder)| ProjectRepository { name, folder }).collect())
}

/// Opens GitHub's page that creates the App, for the owner of the repository in `folder`, and waits, up to ten minutes,
/// for the browser to come back; the App's id. The page that installs the App opens next.
#[tauri::command(async)]
pub(crate) fn create_github_app(app: AppHandle, db: State<Db>, folder: String) -> Result<String, String> {
    github_actions::create_app(&app, &db, Path::new(&folder))
}

#[tauri::command(async)]
pub(crate) fn cancel_github_app_creation() {
    github_actions::cancel_app_creation()
}

/// The names of the saved accounts that hold a token from `claude setup-token`; never the tokens.
#[tauri::command(async)]
pub(crate) fn accounts_with_claude_token(db: State<Db>) -> Result<Vec<String>, String> {
    let saved = with_db(&db, accounts::saved)?;
    Ok(saved.into_iter().filter(|a| accounts::oauth_token(a).is_some()).map(|a| a.name).collect())
}

/// Saves the token of the saved `account`, or else the `token` the user pasted, as the Claude token of the repository in
/// `folder`. One already there stays unless `replace`.
#[tauri::command(async)]
pub(crate) fn set_repository_claude_token(
    db: State<Db>,
    folder: String,
    account: Option<String>,
    token: Option<String>,
    replace: bool,
) -> Result<SecretResult, String> {
    let token = match account {
        Some(name) => with_db(&db, accounts::saved)?
            .iter()
            .find(|a| a.name == name)
            .and_then(accounts::oauth_token)
            .ok_or_else(|| format!("The account {name} has no Claude token in the Keychain."))?,
        None => accounts::check_oauth_token(&token.unwrap_or_default())?.to_string(),
    };
    github_actions::set_claude_token(Path::new(&folder), &token, replace)
}
