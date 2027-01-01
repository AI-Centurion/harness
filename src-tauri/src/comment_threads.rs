//! Comment threads (db/comment_threads.rs): every two minutes, the comments on the Jira issues of the Jira projects and
//! on the GitHub issues and pull requests of the repositories added to Harness's projects, on the items that involve
//! the user, bots' left out (harness-core's jira/involved.rs and git/comment_threads.rs). Each look asks only for the
//! items updated since the last one. The first look of a source only notes the time, so items commented on before it
//! open no tab. A source that fails waits twice as long before each new try, up to half an hour, while the other goes
//! on.

mod backoff;
mod sources;

use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::db::{self, FoundItem};
use crate::{with_db, Db};

pub use sources::reply;

use backoff::Backoff;

const EVERY: Duration = Duration::from_secs(120);

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let (mut github, mut jira) = (Backoff::default(), Backoff::default());
        loop {
            let db = app.state::<Db>();
            github.run("GitHub comments", || look(&db, "comment_threads_github_seen", |since| sources::github(&db, since)));
            jira.run("Jira comments", || look(&db, "comment_threads_jira_seen", |since| sources::jira(&db, since)));
            std::thread::sleep(EVERY);
        }
    });
}

/// What `find` finds since the last look, whose time is under settings key `key`, saved. `find` gets that time, None
/// for the first look, and gives each item with the Harness project it belongs to (none on the first look), or None
/// when the source is not connected, which leaves the last look as it is.
fn look(db: &Db, key: &str, find: impl FnOnce(Option<&str>) -> Result<Option<Vec<(String, FoundItem)>>, String>) -> Result<(), String> {
    let now = with_db(db, db::database_now)?;
    let since = with_db(db, |c| db::get_setting(c, key))?;
    let Some(found) = find(since.as_deref())? else { return Ok(()) };
    for (project, item) in &found {
        with_db(db, |c| db::record_found_item(c, project, item, since.as_deref().unwrap_or(&now)))?;
    }
    with_db(db, |c| db::set_setting(c, key, &now))
}

#[cfg(test)]
mod tests;
