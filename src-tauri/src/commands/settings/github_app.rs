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

/// A repository of a project; one that is in two projects is listed for each.
#[derive(serde::Serialize)]
pub(crate) struct ProjectRepository {
    project_id: String,
    project_name: String,
    /// `owner/name`, lower case.
    name: String,
    folder: String,
    /// The account of the project whose Claude token the repository's runs can use; None when it has none.
    claude_account: Option<String>,
}

/// The repositories of the projects the user sees, from their `origin` remotes.
#[tauri::command(async)]
pub(crate) fn project_repositories(db: State<Db>) -> Result<Vec<ProjectRepository>, String> {
    let mut repositories = Vec::new();
    for project in with_db(&db, |c| db::visible_projects(c, false))? {
        let folders: Vec<String> = project.project_contexts.iter().map(|f| f.path.clone()).collect();
        let claude_account = claude_token(&db, &project)?.map(|(account, _)| account);
        repositories.extend(repos_of(&folders).into_iter().map(|(name, folder)| ProjectRepository {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            name,
            folder,
            claude_account: claude_account.clone(),
        }));
    }
    Ok(repositories)
}

/// The first of the accounts `project` is set to use that holds a token from `claude setup-token`, and the token. The
/// database is let go before the Keychain is read, which can wait on the user.
fn claude_token(db: &Db, project: &db::Project) -> Result<Option<(String, String)>, String> {
    let accounts = with_db(db, |c| accounts::project_accounts(c, project))?;
    Ok(accounts.into_iter().find_map(|a| accounts::oauth_token(&a).map(|token| (a.name, token))))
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

/// Saves `token`, which the user pasted, or else the token of the project's own account, as the Claude token of the
/// repository in `folder`. One already there stays unless `replace`.
#[tauri::command(async)]
pub(crate) fn set_repository_claude_token(
    db: State<Db>,
    project_id: String,
    folder: String,
    token: Option<String>,
    replace: bool,
) -> Result<SecretResult, String> {
    let token = match token {
        Some(token) => accounts::check_oauth_token(&token)?.to_string(),
        None => {
            let projects = with_db(&db, |c| db::visible_projects(c, false))?;
            let project = projects.iter().find(|p| p.id == project_id).ok_or("There is no such project.")?;
            claude_token(&db, project)?.ok_or("The project's account has no Claude token in the Keychain.")?.1
        }
    };
    github_actions::set_claude_token(Path::new(&folder), &token, replace)
}
