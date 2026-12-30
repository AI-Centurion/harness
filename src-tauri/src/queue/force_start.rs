//! Starting an item now, past the queue's limits.

use super::*;

/// The user dragged item `id` to In progress: it ends its pause, goes to the top of its project's queue to run
/// now, and starts as soon as a place is free.
pub fn start_now(app: &AppHandle, id: i64) -> Result<(), String> {
    let db = app.state::<Db>();
    with_db(&db, |c| {
        let item = db::queue_item(c, id)?;
        let first = db::queue_items(c, &item.project_id)?.first().map(|i| i.id).filter(|&f| f != id);
        db::set_queue_overnight(c, id, false)?;
        db::set_queue_paused(c, id, false)?;
        db::move_queue_item(c, id, first)
    })?;
    nudge();
    Ok(())
}

/// "Do it now": starts a worker for item `id` at once, whatever its project's pause, the "Agents in parallel" limit and the
/// project's place in the list, none of which `start_worker` looks at (they live in `to_start`). Returns at once: the
/// start runs on a thread of its own, since it can wait seconds on `STARTING`, the git work and the agent's launch. A
/// failure is recorded on the item, as `step` records one (`fail_start`).
pub fn force_start(app: &AppHandle, id: i64) {
    // Until it starts: one that waits for a working tree is tried again at each `step`, still free to grow the pool.
    FORCED.lock().unwrap_or_else(|e| e.into_inner()).insert(id);
    // Before it returns, so the queue's next load lists the item under In progress.
    FORCE_STARTING.lock().unwrap_or_else(|e| e.into_inner()).insert(id);
    let app = app.clone();
    std::thread::spawn(move || {
        let started = with_db(&app.state::<Db>(), |c| db::list_projects(c, false)).and_then(|projects| start_worker(&app, &projects, id, true, false));
        FORCE_STARTING.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        if let Err(e) = started.or_else(|e| fail_start(&app, id, &e)) {
            eprintln!("queue: item {id}: {e}");
        }
    });
}

/// The "do it now" items whose `force_start` thread is still running.
pub(super) static FORCE_STARTING: LazyLock<Mutex<HashSet<i64>>> = LazyLock::new(Default::default);

/// Marks each queued item of `items` in `starting` as starting: its worker's start is under way. Once the worker runs
/// the item is no longer queued.
pub(super) fn mark_starting(items: &mut [QueueItem], starting: &HashSet<i64>) {
    for item in items.iter_mut().filter(|i| i.state == "queued") {
        item.starting = starting.contains(&item.id);
    }
}

/// `mark_starting` with the items `force_start` is starting now.
pub(super) fn mark_force_starting(items: &mut [QueueItem]) {
    mark_starting(items, &FORCE_STARTING.lock().unwrap_or_else(|e| e.into_inner()));
}

/// Every live item of every project, those `force_start` is starting now marked as starting.
pub(super) fn items_with_force_starting(c: &rusqlite::Connection) -> Result<Vec<QueueItem>, String> {
    let mut items = db::all_queue_items(c)?;
    mark_force_starting(&mut items);
    Ok(items)
}

/// `projects` with each one's `queue` count less its queued items `force_start` is starting now: the queue lists these
/// under In progress, while the database still has them waiting.
pub fn without_force_starting(c: &rusqlite::Connection, mut projects: Vec<db::Project>) -> Vec<db::Project> {
    let ids: Vec<i64> = FORCE_STARTING.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect();
    let starting = ids.into_iter().filter_map(|id| db::queue_item(c, id).ok()).filter(|i| i.state == "queued" && i.archived_at.is_none());
    for item in starting {
        if let Some(p) = projects.iter_mut().find(|p| p.id == item.project_id) {
            p.queue = p.queue.saturating_sub(1);
        }
    }
    projects
}

/// Records that item `id`'s worker could not start because of `error`: queued again for another try, or failed after
/// the last one (`db::fail_work`).
pub(super) fn fail_start(app: &AppHandle, id: i64, error: &str) -> Result<(), String> {
    remove_worker_files(app, id);
    with_db(&app.state::<Db>(), |c| db::fail_work(c, id, "queued", &format!("The worker could not start: {error}")))
}

/// The "do it now" items not started yet (`force_start`).
pub(super) static FORCED: LazyLock<Mutex<HashSet<i64>>> = LazyLock::new(Default::default);

/// Held for the whole of a worker's start, so `step` and `force_start` never start two workers for one item.
pub(super) static STARTING: Mutex<()> = Mutex::new(());
