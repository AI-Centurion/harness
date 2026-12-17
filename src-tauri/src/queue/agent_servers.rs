//! Stops the servers agents started for themselves (`harness server` without `--user-facing`) once their agent ends.
//! The watcher does it on each step, so it catches every way an agent ends, at once when the ending nudges it, and
//! the servers left from before an app start on the first.

use super::*;

/// Stops and deletes each server an agent started for itself whose item has no agent now (`has_agent`). The database
/// is not held while a server ends, which may take seconds.
pub(super) fn stop_agent_servers(app: &AppHandle, items: &[QueueItem], live: &HashSet<String>) -> Result<(), String> {
    let db = app.state::<Db>();
    let to_stop = with_db(&db, |c| crate::servers::agent_servers_to_stop(c, |id| has_agent(items, live, id)))?;
    if to_stop.is_empty() {
        return Ok(());
    }
    let home = home(app)?;
    for server in to_stop {
        crate::servers::end(&home, &server)?;
        with_db(&db, |c| db::delete_server(c, server.id))?;
    }
    Ok(())
}

/// Whether item `id` has an agent: its pane is among the `live` ones, or it is between two panes as its conversation
/// starts again or moves between a terminal and JSON.
pub(super) fn has_agent(items: &[QueueItem], live: &HashSet<String>, id: i64) -> bool {
    let in_pane = items.iter().any(|i| i.id == id && i.worker_pane.as_ref().is_some_and(|p| live.contains(p)));
    in_pane || switching(id) || STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).contains(&id)
}
