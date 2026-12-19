//! Copies the pull requests merged into every project's GitHub repositories into the database (db/merged_prs.rs), so
//! the global metrics pane reads them without asking GitHub: at start-up and every `EVERY` after, one repository after
//! another. A repository's first sync reads the last year; later ones only the days since the last.

use std::path::Path;
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::commands::prs::all_folders;
use crate::{db, git, with_db, Db};
use harness_core::global_metrics::repos_of;

const EVERY: Duration = Duration::from_secs(15 * 60);

pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        sync_all(&app);
        std::thread::sleep(EVERY);
    });
}

/// Syncs each GitHub repository of any project, archived ones too, as the pane counts them.
fn sync_all(app: &AppHandle) {
    let db = app.state::<Db>();
    for (repo, folder) in repos_of(&all_folders(&db)) {
        if let Err(e) = sync(&db, &repo, &folder) {
            eprintln!("merged pull requests: {repo}: {e}");
        }
    }
}

/// Reads the pull requests merged into `repo` since its last sync from folder `folder`, a clone of it, and saves them;
/// a failure is saved for the pane to show, and the next sync reads the same days again.
fn sync(db: &Db, repo: &str, folder: &str) -> Result<(), String> {
    let days = with_db(db, |c| db::merged_sync_days(c, repo))?;
    let Some(last) = days.last() else {
        return Ok(());
    };
    match git::merged_changes(Path::new(folder), repo, &days) {
        Ok(found) => with_db(db, |c| db::record_merged_prs(c, repo, &found, last)),
        Err(e) => with_db(db, |c| db::record_merged_sync_error(c, repo, &e)),
    }
}
