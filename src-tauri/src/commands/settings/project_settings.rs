//! A project's settings and the state its page keeps.

use super::*;

#[derive(serde::Serialize)]
pub(crate) struct ProjectSettings {
    /// Empty when the project has none.
    instructions: String,
    /// The account whose token its runs on GitHub use; empty when it follows the app's choice, given beside it.
    github_runner_account: String,
    app_github_runner_account: String,
}

#[tauri::command(async)]
pub(crate) fn get_project_settings(db: State<Db>, id: String) -> Result<ProjectSettings, String> {
    with_db(&db, |c| {
        Ok(ProjectSettings {
            instructions: db::get_setting(c, &instructions_key(&id))?.unwrap_or_default(),
            github_runner_account: accounts::project_github_runner_account(c, &id)?,
            app_github_runner_account: accounts::github_runner_account(c)?,
        })
    })
}

/// The saved JSON object of a project's state, `{}` when none.
pub(super) fn read_project_state(c: &Connection, id: &str) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    Ok(db::get_setting(c, &state_key(id))?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

/// A project's last view and unsent text, read by each device when it opens the project.
#[tauri::command(async)]
pub(crate) fn get_project_state(db: State<Db>, id: String) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    with_db(&db, |c| read_project_state(c, &id))
}

/// Merges `state` into the saved object: each key given replaces the saved one, and null removes it,
/// so a device saving its view does not overwrite text typed on another.
#[tauri::command(async)]
pub(crate) fn save_project_state(db: State<Db>, id: String, state: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    // The id names a settings key, so only a real id may be saved.
    uuid::Uuid::parse_str(&id).map_err(|_| format!("No project with id {id}."))?;
    with_db(&db, |c| {
        let mut saved = read_project_state(c, &id)?;
        for (k, v) in state {
            if v.is_null() {
                saved.remove(&k);
            } else {
                saved.insert(k, v);
            }
        }
        db::set_setting(c, &state_key(&id), &serde_json::Value::Object(saved).to_string())
    })
}

/// Empty instructions are saved as "", which means none.
#[tauri::command(async)]
pub(crate) fn save_project_settings(db: State<Db>, id: String, instructions: String) -> Result<(), String> {
    // The id names a settings key, so only a real id may be saved.
    uuid::Uuid::parse_str(&id).map_err(|_| format!("No project with id {id}."))?;
    with_db(&db, |c| db::set_setting(c, &instructions_key(&id), instructions.trim()))
}

/// Turns on or off whether the project counts Dependabot's pull requests among the ones that concern the user,
/// and saves the folders whose own choice overrides that.
#[tauri::command(async)]
pub(crate) fn set_project_dependabot_prs(db: State<Db>, id: String, on: bool, overrides: HashMap<String, bool>) -> Result<(), String> {
    // The id names a settings key, so only a real id may be saved.
    uuid::Uuid::parse_str(&id).map_err(|_| format!("No project with id {id}."))?;
    let overrides = serde_json::to_string(&overrides).map_err(|e| e.to_string())?;
    with_db(&db, |c| {
        db::set_setting(c, &db::dependabot_prs_key(&id), if on { "1" } else { "0" })?;
        db::set_setting(c, &db::dependabot_overrides_key(&id), &overrides)
    })
}

/// Saves which of each repository's pull requests the project's list shows, by folder path.
#[tauri::command(async)]
pub(crate) fn set_project_pr_visibility(db: State<Db>, id: String, visibility: HashMap<String, db::PrVisibility>) -> Result<(), String> {
    // The id names a settings key, so only a real id may be saved.
    uuid::Uuid::parse_str(&id).map_err(|_| format!("No project with id {id}."))?;
    let visibility = serde_json::to_string(&visibility).map_err(|e| e.to_string())?;
    with_db(&db, |c| db::set_setting(c, &db::pr_visibility_key(&id), &visibility))
}
