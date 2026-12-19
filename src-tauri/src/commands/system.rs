//! The System project's own views: the one-shot helper runs recorded there (system_runs.rs). Their titles name Slack
//! channels, so the list is Private in access.rs.

use tauri::State;

use crate::db::{self, SystemRun};
use crate::{with_db, Db};

/// The latest helper runs, newest first.
#[tauri::command(async)]
pub(crate) fn list_system_runs(db: State<Db>) -> Result<Vec<SystemRun>, String> {
    with_db(&db, db::list_system_runs)
}
