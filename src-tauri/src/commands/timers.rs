//! The timer pane: a project's timers (db/timers.rs), changing them, and their findings. A finding's Chat and Create
//! ticket buttons use start_conversation and add_queue_item. Prompts and findings may hold production details, so
//! reads are Private and changes Write in access.rs.

use tauri::State;

use crate::db::{self, Timer, TimerFinding};
use crate::{with_db, Db};

/// Every timer, of every project, oldest first.
#[tauri::command(async)]
pub(crate) fn list_timers(db: State<Db>) -> Result<Vec<Timer>, String> {
    with_db(&db, |c| db::list_timers(c, None))
}

/// Adds a timer to `project` that starts a conversation with `prompt` each time `cron` matches.
#[tauri::command(async)]
pub(crate) fn add_timer(db: State<Db>, project: String, cron: String, prompt: String) -> Result<Timer, String> {
    with_db(&db, |c| db::add_timer(c, &project, &cron, &prompt))
}

/// Changes timer `id`'s cron string and prompt.
#[tauri::command(async)]
pub(crate) fn update_timer(db: State<Db>, id: i64, cron: String, prompt: String) -> Result<Timer, String> {
    with_db(&db, |c| db::update_timer(c, id, &cron, &prompt))
}

/// Pauses or resumes timer `id`.
#[tauri::command(async)]
pub(crate) fn pause_timer(db: State<Db>, id: i64, paused: bool) -> Result<Timer, String> {
    with_db(&db, |c| db::set_timer_paused(c, id, paused))
}

/// Deletes timer `id` with its runs and findings.
#[tauri::command(async)]
pub(crate) fn delete_timer(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::remove_timer(c, id))
}

/// Timer `id`'s findings, newest first.
#[tauri::command(async)]
pub(crate) fn timer_findings(db: State<Db>, id: i64) -> Result<Vec<TimerFinding>, String> {
    with_db(&db, |c| db::timer_findings(c, id))
}
