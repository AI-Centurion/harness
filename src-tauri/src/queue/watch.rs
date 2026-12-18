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
    std::thread::spawn(move || loop {
        if let Err(e) = step(&app) {
            eprintln!("queue: {e}");
        }
        let woken = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut woken = WAKE
            .1
            .wait_timeout_while(woken, Duration::from_secs(5), |w| !*w)
            .map(|(w, _)| w)
            .unwrap_or_else(|e| e.into_inner().0);
        *woken = false;
    });
}

pub(super) fn step(app: &AppHandle) -> Result<(), String> {
    watch_disk(app);
    crate::context_map::step(app);
    // First, so no check below takes an agent that died (a Mac sleep, a crash, a quit) for a worker that stopped.
    restart_agents(app);
    // Without tmux's list, every worker would look gone.
    let Some(mut live) = sessions::live_panes() else {
        return Ok(());
    };
    live.extend(crate::agent::live());
    let db = app.state::<Db>();
    // Cleanup items a conversation added from outside the app (main.rs `queue_cleanup`) wait here for a triager.
    for id in with_db(&db, db::untriaged)? {
        let session = uuid::Uuid::new_v4().to_string();
        with_db(&db, |c| db::start_triage(c, id, &session, None))?;
        crate::commands::queue::start_triager(app, id, &session)?;
    }
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let claude = home(app)?.join(".claude");
    for item in with_db(&db, db::all_queue_items)? {
        if let Err(e) = note_question(app, &claude, &projects, &item) {
            eprintln!("queue: item {}: {e}", item.id);
        }
        // Mid-switch between a terminal and JSON, its pane is neither.
        if switching(item.id) {
            continue;
        }
        match item.state.as_str() {
            "working" => check_worker(app, &projects, &item, &live)?,
            // A conversation whose pane closed has ended.
            "talking"
                if !item.worker_pane.as_ref().is_some_and(|p| live.contains(p))
                    && !STARTING_TALKS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .contains(&item.id) =>
            {
                remove_worker_files(app, item.id);
                record_usage(app, &item);
                with_db(&db, |c| db::archive_queue_item(c, item.id, false))?;
            }
            "talking" => {
                if let Err(e) = note_conversation_branch(app, &item) {
                    eprintln!("queue: conversation {}: {e}", item.id);
                }
            }
            "checks" | "review" => {
                if let Err(e) = check_pr(app, &projects, &item, &live) {
                    eprintln!("queue: item {}: {e}", item.id);
                }
            }
            _ => {}
        }
    }
    let after_reports = with_db(&db, db::all_queue_items)?;
    if let Err(e) = stop_agent_servers(app, &after_reports, &live) {
        eprintln!("queue: could not stop the servers of agents that ended: {e}");
    }
    if let Err(e) = deliver_messages(app, &live) {
        eprintln!("queue: could not post the messages left for conversations: {e}");
    }
    // Paused projects and those below the agent work line neither start items nor hold lower ones back; their running
    // workers still count toward the limit.
    let ids = with_db(&db, |c| agent_projects(c, &projects))?;
    let items = with_db(&db, db::all_queue_items)?;
    let total = with_db(&db, agents_at_once)?;
    let limits = with_db(&db, |c| working_limits(c, &ids, total))?;
    let forced: Vec<i64> = {
        let mut f = FORCED.lock().unwrap_or_else(|e| e.into_inner());
        f.retain(|id| items.iter().any(|i| i.id == *id && i.state == "queued"));
        f.iter().copied().collect()
    };
    let picked = to_start(
        &ids,
        &items,
        &|p| limits.get(p).copied().unwrap_or(total),
        total,
        night(),
        &|id| files(app, id),
    )
    .0;
    let gate = memory_gate(
        &oldest_first(&picked, &forced, &items),
        &items,
        memory_short(memory_pressure()),
    );
    for id in gate.mark {
        with_db(&db, |c| db::set_waiting(c, id, Some(MEMORY_SHORT)))?;
    }
    for id in gate.clear {
        with_db(&db, |c| db::pause_waiting(c, id))?;
    }
    for id in gate.start {
        if let Err(e) = start_worker(app, &projects, id, forced.contains(&id)) {
            fail_start(app, id, &e)?;
        }
    }
    Ok(())
}
