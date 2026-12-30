//! The queue's watcher: one step every few seconds, or sooner when nudged.

use super::*;

/// Wakes `watch` at once rather than at its next tick.
pub(super) static WAKE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Asks `watch` to look at the queues now: an item was queued, a worker ended, the setting changed.
pub fn nudge() {
    *WAKE.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
    WAKE.1.notify_one();
}

/// Looks at every queue when Harness starts, when nudged, and every few seconds, which also catches a reordered
/// project list and a worker's pane closing: reads workers' reports, then starts what `to_start` says.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            if let Err(e) = step(&app) {
                eprintln!("queue: {e}");
            }
            let woken = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
            let mut woken = WAKE.1.wait_timeout_while(woken, Duration::from_secs(5), |w| !*w).map(|(w, _)| w).unwrap_or_else(|e| e.into_inner().0);
            *woken = false;
        }
    });
}

pub(super) fn step(app: &AppHandle) -> Result<(), String> {
    // Before anything that can end the step early.
    if let Err(e) = with_db(&app.state::<Db>(), |c| clear_memory_marks(c, memory_held())) {
        eprintln!("queue: could not clear the marks of items that no longer wait on memory: {e}");
    }
    watch_disk(app);
    crate::context_map::step(app);
    // First, so no check below takes an agent that died (a Mac sleep, a crash, a quit) for a worker that stopped.
    restart_agents(app);
    watch_github_workers(app);
    if let Err(e) = sweep_server_folders(app) {
        eprintln!("queue: could not delete the server folders no server owns: {e}");
    }
    // Without tmux's list, every worker would look gone.
    let Some(mut live) = sessions::live_panes() else { return Ok(()) };
    live.extend(crate::agent::live());
    // An item that fails its check still lets the servers of ended agents and archived items stop.
    let checked = check_items(app, &live);
    let db = app.state::<Db>();
    let after_reports = with_db(&db, db::all_queue_items)?;
    if let Err(e) = stop_ended_servers(app, &after_reports, &live) {
        eprintln!("queue: could not stop the servers whose agent ended or whose item was archived: {e}");
    }
    // Before any start, so a ticket no longer needed is not given a worker.
    if let Err(e) = delete_stale_checks_tickets(app) {
        eprintln!("queue: could not delete the checks tickets whose pull request no longer needs them: {e}");
    }
    checked?;
    start_items(app, &live)
}

/// Posts the messages left for conversations and moves those that asked to (`carry_moves`), then starts the queued items the limits and the memory leave room for.
fn start_items(app: &AppHandle, live: &HashSet<String>) -> Result<(), String> {
    if let Err(e) = deliver_messages(app, live) {
        eprintln!("queue: could not post the messages left for conversations: {e}");
    }
    if let Err(e) = carry_moves(app) {
        eprintln!("queue: could not move the conversations that asked to move: {e}");
    }
    let db = app.state::<Db>();
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    // Paused projects and those below the agent work line neither start items nor hold lower ones back; their running
    // workers still count toward the limit.
    let ids = with_db(&db, |c| agent_projects(c, &projects))?;
    let mut items = with_db(&db, db::all_queue_items)?;
    mark_force_starting(&mut items);
    let total = with_db(&db, agents_at_once)?;
    let limits = with_db(&db, |c| working_limits(c, &ids, total))?;
    let forced: Vec<i64> = {
        let mut f = FORCED.lock().unwrap_or_else(|e| e.into_inner());
        f.retain(|id| items.iter().any(|i| i.id == *id && i.state == "queued"));
        f.iter().copied().collect()
    };
    let picked = to_start(&ids, &items, &|p| limits.get(p).copied().unwrap_or(total), total, night(), &|id| files(app, id)).0;
    let gate = memory_gate(&oldest_first(&picked, &forced, &items), &items, memory_held());
    for id in gate.mark {
        with_db(&db, |c| db::set_waiting(c, id, Some(MEMORY_SHORT)))?;
    }
    for id in gate.clear {
        with_db(&db, |c| db::pause_waiting(c, id))?;
    }
    for id in gate.start {
        let now = forced.contains(&id);
        let on_github = items.iter().any(|i| i.id == id && runs_on_github(&i.text));
        if let Err(e) = start_worker(app, &projects, id, now, on_github && !now) {
            fail_start(app, id, &e)?;
        }
    }
    Ok(())
}
