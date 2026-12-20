//! The cloud builds under way, kept in the settings table, and their end: once the issue's pull request is closed or
//! merged, the queue's watcher (`stop_closed_builds`) stops the environment, which takes the development copy and its
//! build link with it, and deletes the other account's token if the build had one.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::*;

/// The settings key holding every build, as a JSON list.
const KEY: &str = "cloud_builds";
/// How often the builds' pull requests are looked at.
const EVERY: Duration = Duration::from_secs(5 * 60);

/// One issue's build.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Record {
    pub issue: u64,
    /// The backend's name, one of `ENVIRONMENTS`.
    pub backend: String,
    /// What names the environment: the codespace's name, or the cloud session's tmux session.
    pub env: String,
    pub fork: String,
    pub branch: String,
    /// The file with the other account's token, when the build runs as that account.
    pub token: Option<PathBuf>,
    /// The issue's pull request, once `open_issue_pr` opened it.
    pub pr: Option<u64>,
}

pub(super) fn all(c: &Connection) -> Result<Vec<Record>, String> {
    let saved = db::get_setting(c, KEY)?.unwrap_or_default();
    Ok(serde_json::from_str(&saved).unwrap_or_default())
}

fn save(c: &Connection, records: &[Record]) -> Result<(), String> {
    db::set_setting(c, KEY, &serde_json::to_string(records).map_err(|e| e.to_string())?)
}

/// The build of `issue`, if one is under way.
pub(super) fn find(c: &Connection, issue: u64) -> Result<Option<Record>, String> {
    Ok(all(c)?.into_iter().find(|r| r.issue == issue))
}

/// Keeps `record`, in place of any build of the same issue.
pub(super) fn put(c: &Connection, record: Record) -> Result<(), String> {
    let mut records = all(c)?;
    records.retain(|r| r.issue != record.issue);
    records.push(record);
    save(c, &records)
}

/// Stops `record`'s environment, deletes its token file and forgets it.
pub(super) fn stop(c: &Connection, record: &Record) -> Result<(), String> {
    backend(&record.backend)?.stop(record)?;
    if let Some(token) = &record.token {
        let _ = std::fs::remove_file(token);
    }
    let mut records = all(c)?;
    records.retain(|r| r.issue != record.issue);
    save(c, &records)
}

/// Whether `state`, `gh pr view`'s, is a pull request's end.
pub(super) fn ended(state: &str) -> bool {
    matches!(state.trim(), "CLOSED" | "MERGED")
}

/// Every `EVERY`, on a thread of its own, stops each build whose pull request has closed or merged. A failure goes
/// to the log and the build is tried again next time.
pub(crate) fn stop_closed_builds(app: &AppHandle) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|t| t.elapsed() < EVERY) {
        return;
    }
    *last = Some(Instant::now());
    let app = app.clone();
    std::thread::spawn(move || {
        let db = app.state::<Db>();
        for record in with_db(&db, all).unwrap_or_default() {
            let Some(pr) = record.pr else { continue };
            let state = gh_as(record.token.as_deref(), &["pr", "view", &pr.to_string(), "--repo", HARNESS_REPO, "--json", "state", "--jq", ".state"]);
            let stopped = state.and_then(|s| if ended(&s) { with_db(&db, |c| stop(c, &record)) } else { Ok(()) });
            if let Err(e) = stopped {
                eprintln!("cloud build of #{}: {e}", record.issue);
            }
        }
    });
}
