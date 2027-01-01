//! The upkeep of what fills the disk: the working trees, the caches and the agents' temporary folders.

use harness_core::temporary_folders;

use super::*;

/// The upkeep of the disk and the pools that runs at start-up and every half hour.
pub fn tidy_disk(app: &AppHandle) {
    wire_kache(app);
    sweep_pools(app);
    clean_temporary_folders(app);
    trim_caches(app);
    // Last: it waits for Claude's answers.
    review_idle_leftovers(app);
}

/// Points cargo at kache for builds in Harness's folder when kache is installed (kache.rs `wire`), with the app's PATH.
/// Run by `tidy_disk`, so kache installed while the app runs is used within half an hour.
fn wire_kache(app: &AppHandle) {
    if let Ok(home) = home(app) {
        harness_core::kache::wire(&home, &std::env::var("PATH").unwrap_or_default());
    }
}

/// Removes the slots' build caches that are too big or for a repository their slot left (git.rs `trim_caches`), and
/// empties Go's and uv's caches when over their limits (`TOOL_CACHES`), with the app's PATH. Logs what it did.
/// A development build leaves Go's and uv's alone: the whole Mac shares them.
fn trim_caches(app: &AppHandle) {
    if let Ok(home) = home(app) {
        let pool = crate::git::pool(&home);
        crate::git::trim_caches(&pool, crate::git::KEEP_AFTER_LEAVING, crate::git::CACHE_LIMIT).iter().for_each(|l| eprintln!("{l}"));
    }
    if cfg!(debug_assertions) {
        return;
    }
    let path = std::env::var("PATH").unwrap_or_default();
    harness_core::tool_caches::TOOL_CACHES.iter().filter_map(|c| c.trim(&path)).for_each(|l| eprintln!("{l}"));
}

/// The setting holding the last night (`temporary_folders::current_night`) the agents' temporary folders were cleaned.
const TEMPORARY_FOLDERS_CLEANED: &str = "temporary_folders_cleaned";

/// Deletes the temporary folders of the agents whose item is archived, once a night (temporary_folders.rs `clean`), or
/// at the first pass after a night the app did not run. A development build leaves them alone: its database does not
/// know the installed app's agents.
fn clean_temporary_folders(app: &AppHandle) {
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
