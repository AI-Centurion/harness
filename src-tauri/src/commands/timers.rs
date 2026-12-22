//! The timer pane: a project's timers (db/timers.rs), changing them, and their runs (db/timer_runs.rs). A finding's
//! Chat button uses start_conversation. Prompts, answers and findings may hold production details, so reads are
//! Private and changes Write in access.rs.

use tauri::{AppHandle, Manager, State};

use crate::commands::queue::{record_add, spawn_triager, write_then_triage};
use crate::db::{self, Timer, TimerRun};
use crate::{with_db, Db};

/// Every timer, of every project, oldest first.
#[tauri::command(async)]
pub(crate) fn list_timers(db: State<Db>) -> Result<Vec<Timer>, String> {
    with_db(&db, |c| db::list_timers(c, None))
}

/// Adds a timer to `project` that starts a conversation with `prompt` each time `cron` matches.
#[tauri::command(async)]
pub(crate) fn add_timer(
    db: State<Db>,
    project: String,
    cron: String,
    prompt: String,
) -> Result<Timer, String> {
    with_db(&db, |c| db::add_timer(c, &project, &cron, &prompt))
}

/// Changes timer `id`'s cron string and prompt.
#[tauri::command(async)]
pub(crate) fn update_timer(
    db: State<Db>,
    id: i64,
    cron: String,
    prompt: String,
) -> Result<Timer, String> {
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

/// Timer `id`'s runs, newest first, each with its findings and its agent's last answer: saved once its conversation
/// ended, else read from the transcript once the agent has finished its turn.
#[tauri::command(async)]
pub(crate) fn timer_runs(app: AppHandle, id: i64) -> Result<Vec<TimerRun>, String> {
    let mut runs = with_db(&app.state::<Db>(), |c| db::timer_runs(c, id))?;
    for run in runs.iter_mut().filter(|r| r.answer.is_none()) {
        run.answer = crate::timers::unsaved_answer(&app, run);
    }
    Ok(runs)
}

/// Records that the user opened run `id`, so it no longer counts in its timer's unread mark.
#[tauri::command(async)]
pub(crate) fn see_timer_run(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::set_run_seen(c, id))
}

/// Adds finding `id` to `project`'s queue as an item and starts its triager, as Add does, and records the item with
/// the finding, so its run shows that it made a ticket.
#[tauri::command]
pub(crate) async fn ticket_timer_finding(
    app: AppHandle,
    project: String,
    id: i64,
) -> Result<(), String> {
    write_then_triage(
        app,
        move |app| {
            let db = app.state::<Db>();
            let finding = with_db(&db, |c| db::timer_finding(c, id))?;
            let (item, session) = record_add(&db, &project, &finding.text, &[], false)?;
            with_db(&db, |c| db::set_finding_ticket(c, id, item))?;
            Ok((item, session))
        },
        spawn_triager,
    )
    .await
}
