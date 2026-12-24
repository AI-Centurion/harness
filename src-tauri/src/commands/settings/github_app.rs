//! The GitHub App that tasks running on GitHub get their repository access from (github_actions/app.rs), and the Claude
//! account whose token they sign in with (accounts/github_runners.rs).

use std::collections::BTreeMap;
use std::path::Path;

use super::*;
use crate::github_actions;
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
}

/// The repositories of the projects the user sees, from their `origin` remotes.
#[tauri::command(async)]
pub(crate) fn project_repositories(db: State<Db>) -> Result<Vec<ProjectRepository>, String> {
    let mut repositories = Vec::new();
    for project in with_db(&db, |c| db::visible_projects(c, false))? {
        let folders: Vec<String> = project.project_contexts.iter().map(|f| f.path.clone()).collect();
        repositories.extend(repos_of(&folders).into_iter().map(|(name, folder)| ProjectRepository {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            name,
            folder,
        }));
    }
    Ok(repositories)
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

/// The repositories that can run queue items on GitHub (`owner/name`) and have a Claude token Harness did not save, which
/// it leaves alone. One GitHub does not answer for is left out.
#[tauri::command(async)]
pub(crate) fn repositories_with_own_claude_token(db: State<Db>) -> Result<Vec<String>, String> {
    let repositories: BTreeMap<String, String> = project_repositories(db.clone())?.into_iter().map(|r| (r.name, r.folder)).collect();
    let mut own = Vec::new();
    for (name, folder) in repositories {
        let folder = Path::new(&folder);
        if !github_actions::has_workflow(folder) {
            continue;
        }
        match github_actions::has_own_token(&db, &name, folder) {
            Ok(true) => own.push(name),
            Ok(false) => {}
            Err(e) => eprintln!("could not list the secrets of {name}: {e}"),
        }
    }
    Ok(own)
}

/// Lets Harness replace the Claude token `repository` (`owner/name`) has, from its next run on.
#[tauri::command(async)]
pub(crate) fn replace_repository_claude_token(db: State<Db>, repository: String) -> Result<(), String> {
    with_db(&db, |c| github_actions::replace_token(c, &repository))
}

/// The app's choice of the account whose token runs on GitHub use: an account, the main login or Automatic.
#[tauri::command(async)]
pub(crate) fn github_runner_account(db: State<Db>) -> Result<String, String> {
    with_db(&db, accounts::github_runner_account)
}

#[tauri::command(async)]
pub(crate) fn set_github_runner_account(db: State<Db>, account: String) -> Result<(), String> {
    with_db(&db, |c| accounts::set_github_runner_account(c, &account))
}

/// Saves the project's own choice; empty follows the app's.
#[tauri::command(async)]
pub(crate) fn set_project_github_runner_account(db: State<Db>, id: String, account: String) -> Result<(), String> {
    // The id names a settings key, so only a real id may be saved.
    uuid::Uuid::parse_str(&id).map_err(|_| format!("No project with id {id}."))?;
    with_db(&db, |c| accounts::set_project_github_runner_account(c, &id, &account))
}
