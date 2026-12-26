//! Giving working tree slots back to the pools, and sweeping them.

use harness_core::temporary_folders;

use super::*;

/// Removes the slots that are not to stay in the pool, and the old pools of one repository each (git.rs
/// `sweep_pools`), and empties the conversations' old pool, which goes once its last tree comes free (git.rs
/// `retire_pool`); a slot is held as in `take_slot_for`. Items that are done and still point at a removed slot hold
/// none after. Run at start-up and every half hour.
pub fn sweep_pools(app: &AppHandle) {
    let db = app.state::<Db>();
    let Ok(home) = home(app) else { return };
    let held = |p: &Path| match with_db(&db, db::all_queue_items) {
        Ok(items) => holder(&items, -1, p),
        Err(e) => Some(e),
    };
    let Ok(size) = with_db(&db, pool_size) else { return };
    let mut removed = crate::git::sweep_pools(&crate::git::pool(&home), size, &held);
    removed.extend(crate::git::retire_pool(&crate::git::old_conversation_pool(&home), &held));
    removed.iter().for_each(|l| eprintln!("{l}"));
    forget_removed_slots(&db);
}

/// Points cargo at kache for builds in Harness's folder when kache is installed (kache.rs `wire`), with the app's PATH.
/// Run with `sweep_pools`, so kache installed while the app runs is used within half an hour.
pub fn wire_kache(app: &AppHandle) {
    if let Ok(home) = home(app) {
        harness_core::kache::wire(&home, &std::env::var("PATH").unwrap_or_default());
    }
}

/// Removes the slots' build caches that are too big or for a repository their slot left (git.rs `trim_caches`), and
/// empties Go's and uv's caches when over their limits (`TOOL_CACHES`), with the app's PATH. Logs what it did.
pub fn trim_caches(app: &AppHandle) {
    if let Ok(home) = home(app) {
        let pool = crate::git::pool(&home);
        crate::git::trim_caches(&pool, crate::git::KEEP_AFTER_LEAVING, crate::git::CACHE_LIMIT).iter().for_each(|l| eprintln!("{l}"));
    }
    let path = std::env::var("PATH").unwrap_or_default();
    harness_core::tool_caches::TOOL_CACHES.iter().filter_map(|c| c.trim(&path)).for_each(|l| eprintln!("{l}"));
}

/// The setting holding the last night (`temporary_folders::current_night`) the agents' temporary folders were cleaned.
const TEMPORARY_FOLDERS_CLEANED: &str = "temporary_folders_cleaned";

/// Deletes the temporary folders of the agents whose item is archived, once a night (temporary_folders.rs `clean`), or
/// at the first pass after a night the app did not run. A development build leaves them alone: its database does not
/// know the installed app's agents.
pub fn clean_temporary_folders(app: &AppHandle) {
    let (db, Ok(home)) = (app.state::<Db>(), home(app)) else { return };
    let night = temporary_folders::current_night();
    let cleaned = with_db(&db, |c| db::get_setting(c, TEMPORARY_FOLDERS_CLEANED));
    if cfg!(debug_assertions) || !cleaned.is_ok_and(|last| last.as_deref() != Some(&night)) {
        return;
    }
    let Ok(items) = with_db(&db, db::all_queue_items) else { return };
    let agents = items.into_iter().filter_map(|i| i.agent_name).collect();
    temporary_folders::clean(&home, &agents).iter().for_each(|l| eprintln!("{l}"));
    let _ = with_db(&db, |c| db::set_setting(c, TEMPORARY_FOLDERS_CLEANED, &night)).inspect_err(|e| eprintln!("Could not save when the temporary folders were cleaned: {e}"));
}

/// The upkeep of the disk and the pools that runs at start-up and every half hour.
pub fn tidy_disk(app: &AppHandle) {
    wire_kache(app);
    sweep_pools(app);
    clean_temporary_folders(app);
    trim_caches(app);
}

/// Clears the working tree of each item that held a slot that is now gone (see `removed_slot_holders`).
pub(super) fn forget_removed_slots(db: &Db) {
    let items = with_db(db, db::all_queue_items).unwrap_or_default();
    for id in removed_slot_holders(&items) {
        let _ = with_db(db, |c| db::set_worktree(c, id, None)).inspect_err(|e| eprintln!("queue: item {id}: could not clear its working tree, which is gone: {e}"));
    }
}

/// The ids of the items in `items` that are not queued, at work, waiting on checks, in review or talking and whose working tree
/// is a slot that no longer exists.
pub(super) fn removed_slot_holders(items: &[QueueItem]) -> Vec<i64> {
    let gone = |w: &str| crate::git::is_slot(Path::new(w)) && !Path::new(w).exists();
    items.iter().filter(|i| !matches!(i.state.as_str(), "queued" | "working" | "checks" | "review" | "talking") && i.worktree.as_deref().is_some_and(gone)).map(|i| i.id).collect()
}

/// Gives back `item`'s working tree when it is a slot of a pool (`release_slot`).
pub fn give_back_slot(app: &AppHandle, item: &QueueItem) -> Result<(), String> {
    match item.worktree.as_deref().filter(|w| crate::git::is_slot(Path::new(w))) {
        Some(slot) => release_slot(app, item, slot),
        None => Ok(()),
    }
}

/// Gives back the slot `slot` of item `item`, moved out of its checks by hand, when git.rs `release_slot` allows: no
/// program runs in it and its commits are on a branch (uncommitted files are stashed). The item then holds none.
pub(super) fn release_slot(app: &AppHandle, item: &QueueItem, slot: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    let in_use = crate::git::process_folders().map_or(true, |f| crate::git::runs_in(&f, Path::new(slot)));
    let root = crate::git::pool(&home(app)?);
    let size = with_db(&db, pool_size)?;
    match crate::git::release_slot(&root, size, Path::new(slot), in_use) {
        Ok(()) => {
            with_db(&db, |c| db::set_worktree(c, item.id, None))?;
            // A waiting item can take it now.
            nudge();
        }
        Err(e) => eprintln!("queue: item {}: kept {slot}: {e}", item.id),
    }
    Ok(())
}

/// The items to try to start, in the order they get a free slot: those that have waited for one longest first, then
/// the rest in `ids`' order. `forced` ("do it now") items that still wait are tried too.
pub(super) fn oldest_first(ids: &[i64], forced: &[i64], items: &[QueueItem]) -> Vec<i64> {
    let since = |id: &i64| items.iter().find(|i| i.id == *id).and_then(|i| i.waiting_since).unwrap_or(i64::MAX);
    let mut all: Vec<i64> = forced.iter().filter(|f| !ids.contains(f)).chain(ids).copied().collect();
    all.sort_by_key(since);
    all
}
