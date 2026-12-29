//! `harness automerge stop "<why>"`, run by a queue worker that has a new question for the user: turns its item's
//! automerge off with the reason, which the queue shows with the item, and GitHub's auto-merge on its pull request
//! with it. Only the user turns automerge on again. A worker on a GitHub runner asks the Mac, which runs
//! `stop_item_automerge` for that run's own item (src-tauri remote/runner/automerge.rs).

use std::path::Path;

use rusqlite::Connection;

use super::{app_db, caller_pane, MAX_TEXT};
use crate::{db, git, queue};

const NOT_A_WORKER: &str = "Not run by a Harness queue worker: only a worker can stop its item's automerge.";

/// `harness automerge stop "<why>"`: `stop_item_automerge` for the item of the worker it runs in (`caller_pane`).
pub fn automerge_stop(args: &[String]) -> Result<String, String> {
    let [reason] = args else { return Err(crate::usage("automerge stop")) };
    let pane = caller_pane().ok_or(NOT_A_WORKER)?;
    let conn = app_db()?;
    let id = db::pane_item(&conn, &pane)?.ok_or(NOT_A_WORKER)?;
    stop_item_automerge(&conn, id, reason, &turn_off_github_auto_merge)
}

/// Stops item `id`'s automerge with `reason` (`db::stop_automerge`), then GitHub's auto-merge on its pull request with
/// `turn_off_github` (`turn_off_github_auto_merge`), and says what it did. Changes nothing on an item without automerge.
/// When GitHub refuses, the item stays stopped and the error says so.
pub fn stop_item_automerge(conn: &Connection, id: i64, reason: &str, turn_off_github: &dyn Fn(&Path, u32) -> Result<bool, String>) -> Result<String, String> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(format!("Say why automerge stops, for the user to read. {}", crate::usage("automerge stop")));
    }
    if reason.len() > MAX_TEXT {
        return Err(format!("The reason is longer than {MAX_TEXT} bytes."));
    }
    let item = db::queue_item(conn, id)?;
    if let Some(earlier) = &item.automerge_stop_reason {
        return Ok(format!("Automerge of item {id} is already stopped, so nothing changed. The reason it shows: {earlier}"));
    }
    if !has_automerge(&item) {
        return Ok(format!("Item {id} has no automerge, so nothing changed: the user merges its pull request."));
    }
    db::stop_automerge(conn, id, reason)?;
    let stopped = format!("Stopped automerge for item {id}. The queue shows \"Automerge stopped: {reason}\" with it, and only the user can turn it on again.");
    let (Some(number), Some(folder)) = (item.pr_number, item.pr_folder.as_deref()) else {
        return Ok(format!("{stopped} It has no pull request yet."));
    };
    stop_github_auto_merge(conn, folder, number, turn_off_github).map(|said| format!("{stopped}{said}")).map_err(|e| format!("{stopped} {e}"))
}

/// Turns GitHub's auto-merge off on pull request `number` in `folder` with `turn_off_github`, and forgets that the user
/// turned it on (`merge_requested`); gives back what to add to the answer.
fn stop_github_auto_merge(conn: &Connection, folder: &str, number: i64, turn_off_github: &dyn Fn(&Path, u32) -> Result<bool, String>) -> Result<String, String> {
    let turned_off = turn_off_github(Path::new(folder), number as u32).map_err(|e| format!("GitHub's auto-merge on pull request #{number} could not be turned off: {e}"))?;
    for how in [queue::GITHUB_AUTO_MERGE, queue::GITHUB_AUTO_MERGE_HELD] {
        db::clear_merge_requested(conn, folder, number, how)?;
    }
    Ok(if turned_off { format!(" GitHub's auto-merge on pull request #{number} is off too.") } else { String::new() })
}

/// Whether `item`'s pull request merges without the user: Harness merges it (`queue::harness_merges`), or GitHub's
/// auto-merge is on for it, or held off until its screenshots are there.
fn has_automerge(item: &db::QueueItem) -> bool {
    let github = matches!(item.merge_requested.as_deref(), Some(queue::GITHUB_AUTO_MERGE | queue::GITHUB_AUTO_MERGE_HELD));
    queue::harness_merges(item) || github
}

/// Turns GitHub's auto-merge off on pull request `number` in `folder` when it is on; gives back whether it was.
pub fn turn_off_github_auto_merge(folder: &Path, number: u32) -> Result<bool, String> {
    if !git::auto_merge_on(folder, number)? {
        return Ok(false);
    }
    git::disable_auto_merge(folder, number).map(|()| true)
}

#[cfg(test)]
#[path = "automerge_tests.rs"]
mod tests;
