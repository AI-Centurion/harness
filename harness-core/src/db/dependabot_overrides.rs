//! A project's Dependabot switch and its per-folder choices, stored as one JSON map under `dependabot_overrides_key`.

use super::*;

/// Whether the project shows Dependabot's pull requests: on unless it was saved as off.
pub fn dependabot_prs(conn: &Connection, id: &str) -> Result<bool, String> {
    Ok(get_setting(conn, &dependabot_prs_key(id))?.as_deref() != Some("0"))
}

/// The folders whose own Dependabot choice overrides the project's, by path.
pub fn dependabot_overrides(conn: &Connection, id: &str) -> Result<HashMap<String, bool>, String> {
    Ok(get_setting(conn, &dependabot_overrides_key(id))?.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
}

/// Saves whether the project shows Dependabot's pull requests for one folder, keeping the other folders' choices.
/// A choice equal to the project's own switch drops the folder's override instead.
pub fn set_folder_dependabot(conn: &Connection, id: &str, path: &str, dependabot: bool) -> Result<(), String> {
    let mut overrides = dependabot_overrides(conn, id)?;
    if dependabot == dependabot_prs(conn, id)? {
        overrides.remove(path);
    } else {
        overrides.insert(path.to_string(), dependabot);
    }
    set_setting(conn, &dependabot_overrides_key(id), &serde_json::to_string(&overrides).map_err(|e| e.to_string())?)
}

/// Adds a project context as `add_project_context` does and, when `dependabot` is given, saves the folder's Dependabot
/// choice in the same transaction. False if the folder was already there.
pub fn add_project_context_with_dependabot(conn: &Connection, id: &str, path: &str, dependabot: Option<bool>) -> Result<bool, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let added = add_project_context(&tx, id, path)?;
    if let Some(dependabot) = dependabot {
        set_folder_dependabot(&tx, id, path, dependabot)?;
    }
    tx.commit().map_err(err)?;
    Ok(added)
}
