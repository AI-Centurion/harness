//! Deleting the queued tickets that fix a pull request's failed checks once there is nothing left to fix.

use super::*;

/// Whether `item` is a `checks` ticket (`add_one`) still waiting in Todo or Overnight that no worker has taken: none
/// runs or ever ran, here or on GitHub, and none is starting (`starting`).
pub(super) fn untaken_checks_ticket(item: &QueueItem, starting: bool) -> bool {
    item.kind.as_deref() == Some("checks")
        && item.state == "queued"
        && item.archived_at.is_none()
        && item.worker_pane.is_none()
        && !item.worker_started
        && !starting
}

/// Whether untaken checks ticket `item` is no longer needed, given its pull request `pr` with `checks` as
/// `crate::git::checks` gives them: the pull request is merged or closed, or every check on its head commit passed.
/// Checks still running, none reported yet, or failed keep it.
pub(super) fn checks_ticket_is_stale(item: &QueueItem, starting: bool, pr: &Value) -> bool {
    untaken_checks_ticket(item, starting) && (matches!(pr["state"].as_str(), Some("MERGED" | "CLOSED")) || pr["checks"]["state"] == "passed")
}

/// The items whose worker is starting now, or waits to start past the limits ("do it now").
fn starting_items() -> HashSet<i64> {
    let forced = FORCED.lock().unwrap_or_else(|e| e.into_inner()).clone();
    forced.into_iter().chain(FORCE_STARTING.lock().unwrap_or_else(|e| e.into_inner()).iter().copied()).collect()
}

/// Deletes, as the Discard button does, every untaken checks ticket of every project (paused or at its limit too)
/// whose pull request no longer needs it. Each pull request is read at most every `CHECKS_EVERY`, outside the database
/// lock, and the ticket is read again under the lock before it goes, so one a worker took meanwhile stays.
pub(super) fn delete_stale_checks_tickets(app: &AppHandle) -> Result<(), String> {
    let starting = starting_items();
    let items = with_db(&app.state::<Db>(), db::all_queue_items)?;
    for item in items.iter().filter(|i| untaken_checks_ticket(i, starting.contains(&i.id))) {
        let (Some(number), Some(folder)) = (item.pr_number, item.pr_folder.as_deref()) else { continue };
        if !due_for_check(item.id) {
            continue;
        }
        let Some(pr) = read_pr(folder, number) else { continue };
        if !checks_ticket_is_stale(item, false, &pr) {
            continue;
        }
        crate::commands::queue::discard_item_if(app, item.id, |now| checks_ticket_is_stale(now, starting_items().contains(&now.id), &pr))?;
    }
    Ok(())
}

/// Pull request `number` in `folder` with its `checks`: from the repository's cached list of open pull requests, or,
/// when it is not there (merged, closed, or past the list's length), read alone. None when GitHub cannot be read.
fn read_pr(folder: &str, number: i64) -> Option<Value> {
    let open = crate::git::pull_requests_within(Path::new(folder), CHECKS_EVERY).ok()?;
    if let Some(pr) = open.as_array()?.iter().find(|p| p["number"].as_i64() == Some(number)) {
        return Some(pr.clone());
    }
    let mut pr = view_pr(folder, number).ok()?;
    pr["checks"] = pr_checks(&pr);
    Some(pr)
}
