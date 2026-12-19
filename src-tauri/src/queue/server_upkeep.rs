//! Stops the servers whose work has ended: an agent's own (`harness server` without `--user-facing`) once its agent
//! ends, a user-facing one once its item is archived. The watcher does it on each step, so it catches every way an
//! agent ends or an item is archived, at once when that nudges it, and the servers left from before an app start on
//! the first. It also deletes the server folders no server owns, on the first step and every `SWEEP_EVERY` after.

use super::*;

/// How often the watcher deletes the server folders no server owns.
pub(super) const SWEEP_EVERY: Duration = Duration::from_secs(10 * 60);

/// When the watcher last deleted the server folders no server owns; None before its first step.
static LAST_SWEEP: Mutex<Option<Instant>> = Mutex::new(None);

/// Stops and deletes each server whose work has ended (harness-core `stop_ended_servers`), an agent's own going when
/// its item has no agent now (`has_agent`).
pub(super) fn stop_ended_servers(
    app: &AppHandle,
    items: &[QueueItem],
    live: &HashSet<String>,
) -> Result<(), String> {
    crate::servers::stop_ended_servers(
        &app.state::<Db>(),
        || home(app),
        |id| has_agent(items, live, id),
    )
}

/// Whether item `id` has an agent: its pane is among the `live` ones, or it is between two panes as its conversation
/// starts again or moves between a terminal and JSON. An archived item, missing from `items`, has none.
pub(super) fn has_agent(items: &[QueueItem], live: &HashSet<String>, id: i64) -> bool {
    let in_pane = items
        .iter()
        .any(|i| i.id == id && i.worker_pane.as_ref().is_some_and(|p| live.contains(p)));
    in_pane
        || switching(id)
        || STARTING_TALKS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&id)
}

/// Deletes the server folders no server owns (harness-core `sweep_folders`) on the watcher's first step and once
/// `SWEEP_EVERY` has passed since the last time.
pub(super) fn sweep_server_folders(app: &AppHandle) -> Result<(), String> {
    if !sweep_due(
        &mut LAST_SWEEP.lock().unwrap_or_else(|e| e.into_inner()),
        Instant::now(),
    ) {
        return Ok(());
    }
    let servers = with_db(&app.state::<Db>(), db::all_servers)?;
    crate::servers::sweep_folders(&home(app)?, &servers)
}

/// Whether a sweep is due at `now` after the one at `last`; if so, records `now` as the last.
pub(super) fn sweep_due(last: &mut Option<Instant>, now: Instant) -> bool {
    let due = last.is_none_or(|t| now.duration_since(t) >= SWEEP_EVERY);
    if due {
        *last = Some(now);
    }
    due
}
