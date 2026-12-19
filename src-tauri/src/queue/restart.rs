//! Restarting agents that stopped when Harness did.

use super::*;

/// When each item's JSON agent was last started again by `restart_agents`.
pub(super) static RESTARTED: LazyLock<Mutex<HashMap<i64, Instant>>> =
    LazyLock::new(Default::default);

/// How long after a restart an agent that dies again is left dead, so the usual checks end it (`check_worker`,
/// `step`'s ended conversation) rather than it restarting every few seconds.
pub(super) const RESTART_AGAIN: Duration = Duration::from_secs(60);

/// Starts again each worker and conversation whose agent without a terminal has died (a Mac sleep, a crash, a quit),
/// resuming its session on the account it ran on; one cut off mid-turn is told so. Called on every `step`.
pub(super) fn restart_agents(app: &AppHandle) {
    let db = app.state::<Db>();
    let (Ok(projects), Ok(items)) = (
        with_db(&db, |c| db::list_projects(c, false)),
        with_db(&db, db::all_queue_items),
    ) else {
        return;
    };
    let now = Instant::now();
    for item in items
        .iter()
        .filter(|i| matches!(i.state.as_str(), "working" | "checks" | "talking"))
    {
        let (Some(pane), Some(session_id)) = (
            item.worker_pane.as_deref(),
            item.worker_session_id.as_deref(),
        ) else {
            continue;
        };
        // One that ended on a full disk would end again; `restart_disk_stopped` starts it once there is room.
        if !crate::agent::is_json(pane)
            || crate::agent::alive(pane)
            || switching(item.id)
            || disk_low()
        {
            continue;
        }
        // A conversation's first seconds belong to `watch_start`; a worker that wrote its report is done.
        let starting = STARTING_TALKS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&item.id);
        if starting
            || item.state == "working" && report_path(app, item.id).is_ok_and(|p| p.exists())
        {
            continue;
        }
        let mut restarted = RESTARTED.lock().unwrap_or_else(|e| e.into_inner());
        if restarted
            .get(&item.id)
            .is_some_and(|t| now.duration_since(*t) < RESTART_AGAIN)
        {
            continue;
        }
        // Read again: the user may have ended it since the list was read.
        if with_db(&db, |c| db::queue_item(c, item.id))
            .ok()
            .and_then(|i| i.worker_pane)
            .as_deref()
            != Some(pane)
        {
            continue;
        }
        restarted.insert(item.id, now);
        let account = crate::agent::account(pane).unwrap_or_else(|| accounts::MAIN.into());
        let note = (!crate::agent::ended(pane)).then_some(CUT_OFF);
        if let Err(e) = resume(app, &projects, item, pane, session_id, &account, Some(note)) {
            eprintln!(
                "queue: item {}: could not start its agent again: {e}",
                item.id
            );
        }
    }
}
