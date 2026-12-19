//! The System project's own views and agents: the one-shot helper runs recorded there (system_runs.rs), and the
//! feature-request conversation. Run titles name Slack channels, so the list is Private in access.rs.

use tauri::{AppHandle, State};

use crate::db::{self, QueueItem, SystemRun};
use crate::{queue, with_db, Db};

/// The latest helper runs, newest first.
#[tauri::command(async)]
pub(crate) fn list_system_runs(db: State<Db>) -> Result<Vec<SystemRun>, String> {
    with_db(&db, db::list_system_runs)
}

/// Starts a feature-request conversation in the System project; returns its row, for the window to open.
#[tauri::command(async)]
pub(crate) fn start_feature_request(app: AppHandle) -> Result<QueueItem, String> {
    queue::start_feature_request(&app)
}
