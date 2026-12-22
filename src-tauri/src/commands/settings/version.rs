//! The app's version, its updates and release history, and restarting it.

use super::*;

/// The running version. The page no longer calls it: `update_status` carries the version too, on the phone as well.
#[tauri::command(async)]
pub(crate) fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command(async)]
pub(crate) fn update_status(app: AppHandle) -> update::Report {
    update::report(&app)
}

/// Every release's notes, and the version that ran when the dialog was last opened, for the About dialog; asked for
/// when it opens.
#[derive(serde::Serialize)]
pub(crate) struct ReleaseHistory {
    seen: Option<String>,
    notes: Vec<update::Notes>,
}

#[tauri::command]
pub(crate) async fn release_history(
    app: AppHandle,
    db: State<'_, Db>,
) -> Result<ReleaseHistory, String> {
    // Opening the dialog marks the running version seen, so the next open lists only what came after.
    let seen = with_db(&db, |c| {
        let seen = match update::seen_version(c)? {
            Some(seen) => Some(seen),
            // The first open since this was added: what came with the upgrade is still new.
            None => update::previous_version(c)?,
        };
        update::mark_seen(c, &app.package_info().version.to_string())?;
        Ok(seen)
    })?;
    let notes = tauri::async_runtime::spawn_blocking(update::history)
        .await
        .map_err(|e| e.to_string())??;
    Ok(ReleaseHistory { seen, notes })
}

/// Downloads and installs the version the upgrade button names, then restarts; off the main thread while it downloads.
#[tauri::command]
pub(crate) async fn restart_to_update(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || update::install(&app))
        .await
        .map_err(|e| e.to_string())?
}

/// Quits and opens Harness again, from the About dialog; tmux sessions and the agents in them keep running, as on an update.
#[tauri::command(async)]
pub(crate) fn restart_app(app: AppHandle) -> Result<(), String> {
    update::restart(&app)
}
