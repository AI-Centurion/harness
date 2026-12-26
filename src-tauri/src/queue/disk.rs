//! Stopping work while the disk is full, and restarting what it stopped.

use super::*;

/// Whether the disk had less than `LOW_DISK` free at the last `watch_disk`, and when it last cleaned the free slots.
pub(super) static DISK: Mutex<(bool, Option<Instant>)> = Mutex::new((false, None));

/// How often `watch_disk` cleans the free slots while less than `LOW_DISK` is free.
const CLEAN_EVERY_WHEN_LOW: Duration = Duration::from_secs(5 * 60);

/// How often it does while less than `CLEAN_BELOW` is free: seldom enough that a tree given back keeps its build for the
/// next agent most of the time.
const CLEAN_EVERY: Duration = Duration::from_secs(30 * 60);

/// Whether to clean the free slots with `free` bytes free, `since` after they were last cleaned (None: not yet).
pub(super) fn cleaning_due(free: u64, since: Option<Duration>) -> bool {
    let every = if free < crate::git::LOW_DISK { CLEAN_EVERY_WHEN_LOW } else { CLEAN_EVERY };
    free < crate::git::CLEAN_BELOW && since.is_none_or(|t| t > every)
}

pub(super) fn disk_low() -> bool {
    DISK.lock().unwrap_or_else(|e| e.into_inner()).0
}

/// Reads the disk's free space. When `cleaning_due`, removes the ignored files of every free slot (`clean_pools`). Once it
/// is back to `LOW_DISK` or more, starts again the agents the full disk stopped
/// (`restart_disk_stopped`).
pub(super) fn watch_disk(app: &AppHandle) {
    let Ok(home) = home(app) else { return };
    let Some(mut free) = crate::git::free_space(&home) else { return };
    let mut disk = DISK.lock().unwrap_or_else(|e| e.into_inner());
    if cleaning_due(free, disk.1.map(|t| t.elapsed())) {
        disk.1 = Some(Instant::now());
        let db = app.state::<Db>();
        let held = |p: &Path| with_db(&db, db::all_queue_items).map_or_else(Some, |items| holder(&items, -1, p));
        free = clean_pools(&home, &held).1.unwrap_or(free);
    }
    let was_low = std::mem::replace(&mut disk.0, free < crate::git::LOW_DISK);
    drop(disk);
    if was_low && free >= crate::git::LOW_DISK {
        restart_disk_stopped(app);
    }
}

/// What an agent the full disk stopped hears when it is started again.
pub(super) const DISK_FREED: &str = "The disk was full, and space has been freed now. Check what failed for lack of space, then go on.";

/// Starts again, telling them `DISK_FREED`, the agents at work, waiting on checks or talking that the full disk stopped
/// (`restart_if_disk_stopped`).
pub(super) fn restart_disk_stopped(app: &AppHandle) {
    let db = app.state::<Db>();
    let (Ok(projects), Ok(items), Ok(home)) = (with_db(&db, |c| db::list_projects(c, false)), with_db(&db, db::all_queue_items), home(app)) else { return };
    for item in items.iter().filter(|i| matches!(i.state.as_str(), "working" | "checks" | "talking")) {
        if let Err(e) = restart_if_disk_stopped(app, &projects, &home, item) {
            eprintln!("queue: item {}: could not start its agent again after the disk filled: {e}", item.id);
        }
    }
}

/// Starts item `item`'s agent again, telling it `DISK_FREED`, when the full disk stopped it: its transcript ends on "No
/// space left on device" (`disk_stopped`), or it has no terminal and ended while the disk was low. Leaves it alone when
/// it is switching, starting, restarted within `RESTART_AGAIN` (`restart_due`), or done with a report.
pub(super) fn restart_if_disk_stopped(app: &AppHandle, projects: &[db::Project], home: &Path, item: &QueueItem) -> Result<(), String> {
    let (Some(pane), Some(session), Some(project)) = (item.worker_pane.as_deref(), item.worker_session_id.as_deref(), projects.iter().find(|p| p.id == item.project_id)) else { return Ok(()) };
    if left_alone(app, item) {
        return Ok(());
    }
    let dead = crate::agent::is_json(pane) && !crate::agent::alive(pane);
    let Ok(folder) = main_folder(app, project) else { return Ok(()) };
    let transcript = sessions::records_dir(&home.join(".claude"), &folder).join(format!("{session}.jsonl"));
    if !dead && !disk_stopped(&transcript) {
        return Ok(());
    }
    // Held until the agent is started, as in `restart_agents`.
    let mut restarted = RESTARTED.lock().unwrap_or_else(|e| e.into_inner());
    if !restart_due(&mut restarted, item.id, Instant::now()) {
        return Ok(());
    }
    if !dead {
        return tmux::send_auto(pane, &[], DISK_FREED);
    }
    let account = crate::agent::account(pane).unwrap_or_else(|| accounts::MAIN.into());
    resume(app, projects, item, pane, session, &account, Some(DISK_FREED))
}

/// Whether the queue leaves item `item`'s agent alone: it is switching to or from a terminal, a conversation in its
/// first seconds, or a worker that wrote its report.
pub(super) fn left_alone(app: &AppHandle, item: &QueueItem) -> bool {
    let starting = STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).contains(&item.id);
    let on_github = item.worker_pane.as_deref().is_some_and(|p| crate::agent::remote_run(p).is_some());
    on_github || switching(item.id) || starting || item.state == "working" && report_path(app, item.id).is_ok_and(|p| p.exists())
}

/// Whether item `id` may be restarted at `now`: not restarted within `RESTART_AGAIN` (`restarted`). When it may, records
/// `now` as its restart.
pub(super) fn restart_due(restarted: &mut HashMap<i64, Instant>, id: i64, now: Instant) -> bool {
    if restarted.get(&id).is_some_and(|t| now.duration_since(*t) < RESTART_AGAIN) {
        return false;
    }
    restarted.insert(id, now);
    true
}

/// Whether the transcript at `transcript` ends on a write that failed for lack of disk space: "No space left on
/// device" (ENOSPC) in its last few kilobytes.
pub(super) fn disk_stopped(transcript: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(transcript) else { return false };
    let _ = file.seek(SeekFrom::End(-4096)).or_else(|_| file.seek(SeekFrom::Start(0)));
    let mut tail = Vec::new();
    let _ = file.read_to_end(&mut tail);
    let tail = String::from_utf8_lossy(&tail);
    tail.contains("No space left on device") || tail.contains("ENOSPC")
}
