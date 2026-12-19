//! The Backups tab, and the backup offer on the setup page: the switch, the last backup, and the backup key. All at
//! the Mac only: labelled Mac in access.rs.

use super::*;
use crate::backup;

#[tauri::command(async)]
pub(crate) fn backup_status(db: State<Db>) -> Result<backup::Status, String> {
    with_db(&db, backup::status)
}

/// Turns backups on and starts the first one; the backup key when this made it, for the user to save.
#[tauri::command(async)]
pub(crate) fn enable_backup(app: AppHandle) -> Result<Option<String>, String> {
    backup::enable(&app)
}

#[tauri::command(async)]
pub(crate) fn disable_backup(db: State<Db>) -> Result<(), String> {
    with_db(&db, backup::disable)
}

#[tauri::command(async)]
pub(crate) fn backup_key() -> Result<String, String> {
    backup::key()
}
