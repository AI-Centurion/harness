//! A project's per-folder Dependabot choices, stored as one JSON map under `dependabot_overrides_key`.

use super::*;

/// Saves whether the project shows Dependabot's pull requests for one folder, keeping the other folders' choices.
/// A choice equal to the project's own switch drops the folder's override instead.
pub fn set_folder_dependabot(conn: &Connection, id: &str, path: &str, dependabot: bool) -> Result<(), String> {
    let project_default = get_setting(conn, &dependabot_prs_key(id))?.as_deref() != Some("0");
    let key = dependabot_overrides_key(id);
    let mut overrides: HashMap<String, bool> = get_setting(conn, &key)?.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    if dependabot == project_default {
        overrides.remove(path);
    } else {
        overrides.insert(path.to_string(), dependabot);
    }
    set_setting(conn, &key, &serde_json::to_string(&overrides).map_err(|e| e.to_string())?)
}
