//! A project's queue limits: paused, working limit, and what it waits for.

use super::*;

/// Why this project's queued items do not start: the project above it they wait for, or the agent work line (see
/// queue::ahead).
#[tauri::command]
pub(crate) async fn queue_ahead(
    app: AppHandle,
    project: String,
) -> Result<Option<queue::Ahead>, String> {
    tauri::async_runtime::spawn_blocking(move || queue::ahead(&app, &project))
        .await
        .map_err(|e| e.to_string())?
}

/// Whether project `project`'s queue is paused: no new worker starts in it until it is resumed.
#[tauri::command(async)]
pub(crate) fn queue_paused(db: State<Db>, project: String) -> Result<bool, String> {
    Ok(with_db(&db, queue::paused)?.contains(&project))
}

/// Pauses or resumes project `project`'s queue; workers already running carry on either way.
#[tauri::command(async)]
pub(crate) fn set_queue_paused(db: State<Db>, project: String, on: bool) -> Result<(), String> {
    with_db(&db, |c| queue::set_paused(c, &project, on))?;
    queue::nudge();
    Ok(())
}

/// How many of project `project`'s queue items may be worked on at a time (its Work in Progress Limit), and the
/// "Agents in parallel" setting that bounds it.
#[tauri::command(async)]
pub(crate) fn queue_working_limit(
    db: State<Db>,
    project: String,
) -> Result<(usize, usize), String> {
    with_db(&db, |c| {
        let max = queue::agents_at_once(c)?;
        Ok((queue::working_limit(c, &project, max)?, max))
    })
}

/// The limits that keep project `project`'s waiting items from starting (see queue::full_limits).
#[tauri::command]
pub(crate) async fn queue_full_limits(
    app: AppHandle,
    project: String,
) -> Result<queue::FullLimits, String> {
    tauri::async_runtime::spawn_blocking(move || queue::queue_full_limits(&app, &project))
        .await
        .map_err(|e| e.to_string())?
}

/// Caps how many of project `project`'s queue items are worked on at a time; lowering it stops new starts, running
/// workers carry on.
#[tauri::command(async)]
pub(crate) fn set_queue_working_limit(
    db: State<Db>,
    project: String,
    n: usize,
) -> Result<(), String> {
    with_db(&db, |c| {
        queue::set_working_limit(c, &project, n, queue::agents_at_once(c)?)
    })?;
    queue::nudge();
    Ok(())
}
