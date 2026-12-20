//! Phone access: turning it on and off, and how the link to the relay is.

use super::*;

/// Phone access, sharing and the link to the relay (see remote.rs), looked up again each time Settings asks.
#[tauri::command(async)]
pub(crate) fn remote_access(app: AppHandle) -> Result<remote::Status, String> {
    remote::status(&app)
}

/// Saved and applied at once, not with the rest of Settings.
#[tauri::command(async)]
pub(crate) fn set_remote_access(app: AppHandle, db: State<Db>, on: bool) -> Result<remote::Status, String> {
    with_db(&db, |c| db::set_setting(c, remote::ON, &on.to_string()))?;
    remote::switched(&app)
}
