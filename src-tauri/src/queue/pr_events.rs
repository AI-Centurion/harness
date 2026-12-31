//! Acting on a pull request's changes: follow-ups, closing and archiving its item, failures and comments.

use super::*;

/// Records what pull request `pr` of `item`, in `folder`, shows: a conflict that started or cleared, the checks run
/// once its checks end (`checks`), and the head branch when a worker opened its own pull request
/// from another's branch.
pub(super) fn note_pr_changes(app: &AppHandle, folder: &str, item: &QueueItem, pr: &Value, checks: &Value) -> Result<(), String> {
    let db = app.state::<Db>();
    if let Some(event) = conflict_event(pr, with_db(&db, |c| db::last_event(c, item.id, &["conflict", "conflict_cleared"]))?.as_deref()) {
        with_db(&db, |c| db::add_event(c, item.id, event, None))?;
    }
    if matches!(checks["state"].as_str(), Some("passed" | "failed")) {
        if let Err(e) = record_checks_run(app, folder, item.id, pr["headRefOid"].as_str().unwrap_or_default()) {
            eprintln!("queue: item {}: checks: {e}", item.id);
        }
    }
    if let Some(head_branch) = changed_head_branch(pr, item) {
        with_db(&db, |c| db::set_branch(c, item.id, head_branch))?;
    }
    Ok(())
}

/// Adds what `item`'s pull request `pr` (`number`, in `folder`) calls for: for an open pull request that merges by itself
/// (`merges_itself`), its merge once its checks pass, its worker has finished (`merge_when_ready`, `worker_finished`) and
/// it is not `held` back by a question for the user, missing screenshots or comments its worker is answering, after which the next poll sees it merged and archives the item.
pub(super) fn add_pr_follow_ups(app: &AppHandle, folder: &str, item: &QueueItem, number: i64, pr: &Value, held: bool) -> Result<(), String> {
    if merges_itself(item, pr) {
        let finished = worker_finished(&with_db(&app.state::<Db>(), |c| Ok(agent_of(c, item.clone())))?);
        merge_when_ready(app, folder, item.id, number, pr, finished, held)?;
    }
    Ok(())
}

/// Whether `pr` is the open pull request of an item Harness merges once its checks pass (`harness_merges`).
pub(super) fn merges_itself(item: &QueueItem, pr: &Value) -> bool {
    harness_core::queue::harness_merges(item) && pr["state"] == "OPEN"
}

/// Whether `agent`, the item that runs an item's worker (`agent_of`), has finished: its worker is closed, as it is once
/// the checks passed and the item went to review, or the user ended it. A worker kept to fix failed checks still runs.
pub(super) fn worker_finished(agent: &QueueItem) -> bool {
    agent.worker_pane.is_none() && !matches!(agent.state.as_str(), "working" | "talking")
}

/// Closes `item`'s worker in `pane` (empty for none) and archives the item.
pub(super) fn archive_checked_item(app: &AppHandle, item: &QueueItem, pane: &str) -> Result<(), String> {
    if !pane.is_empty() {
        let _ = tmux::kill_pane(pane);
    }
    record_usage(app, item);
    with_db(&app.state::<Db>(), |c| db::archive_queue_item(c, item.id, false))?;
    close_linked_issue(app, item.id, false);
    remove_brief(app, item.id);
    CHECKED.lock().unwrap_or_else(|e| e.into_inner()).remove(&item.id);
    Ok(())
}

/// Adds to item `id`'s brief that its pull request `number` (`pr`) was closed without a merge, so a retry's worker knows.
pub(super) fn note_closed_pr(app: &AppHandle, id: i64, number: i64, pr: &Value) -> Result<(), String> {
    use std::io::Write;
    let url = pr["url"].as_str().unwrap_or_default();
    let note = format!("\n\n## Earlier pull request\nPull request #{number} ({url}) was closed without being merged. Open a new pull request for this work.\n");
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(brief_path(app, id)?)
        .and_then(|mut f| f.write_all(note.as_bytes()))
        .map_err(|e| format!("Could not add the closed pull request to the ticket: {e}"))
}

/// Closes `item`'s worker in `pane` (empty for none) and records its usage; the caller moves the item on.
pub(super) fn close_worker(app: &AppHandle, item: &QueueItem, pane: &str) {
    if !pane.is_empty() {
        let _ = tmux::kill_pane(pane);
        record_usage(app, item);
    }
}

/// Tells `item`'s worker that the checks (`checks`) of its pull request `pr` (`number`) failed (`tell_or_requeue`), in one
/// message with the `comments` that came in the same poll, so a requeued item's next worker gets both.
pub(super) fn report_failure(app: &AppHandle, item: &QueueItem, number: i64, live: &std::collections::HashSet<String>, pr: &Value, checks: &Value, comments: &[WorkerComment]) -> Result<(), String> {
    let head = pr["headRefOid"].as_str().unwrap_or_default();
    let told = tell_or_requeue(app, item, live, &checks_failed_message(number, checks, comments), head)?;
    if told == Told::Worker {
        with_db(&app.state::<Db>(), |c| db::saw_checks(c, item.id, pr["url"].as_str().unwrap_or_default(), head))?;
    }
    note_handed_over(app, item, comments, &told)
}

/// What `item`'s worker is told when the checks (`checks`) of its pull request `number` failed, followed by the message
/// about the `comments` that came in the same poll, so one worker gets both.
pub(super) fn checks_failed_message(number: i64, checks: &Value, comments: &[WorkerComment]) -> String {
    let failing: Vec<&str> = checks["failing"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).collect();
    let failure = prompts::fill(CHECKS_FAILED, &[("number", &number.to_string()), ("failing", &failing.join(", "))]);
    if comments.is_empty() {
        return failure;
    }
    format!("{failure}\n\n{}", comments_message(number, comments))
}

/// Gives `item`'s worker the new `comments` on its pull request `number` (`tell_or_requeue`). The commit whose failed
/// checks were told stays `item`'s `checks_head`, so a failure on a later commit is still told. Gives back who got them:
/// `Nobody` when there are none.
pub(super) fn report_comments(app: &AppHandle, item: &QueueItem, number: i64, live: &std::collections::HashSet<String>, comments: &[WorkerComment]) -> Result<Told, String> {
    if comments.is_empty() {
        return Ok(Told::Nobody);
    }
    let told = tell_or_requeue(app, item, live, &comments_message(number, comments), item.checks_head.as_deref().unwrap_or_default())?;
    note_handed_over(app, item, comments, &told)?;
    Ok(told)
}

/// Records that `comments` went to `item`'s worker, unless no one was `told`: the next poll tries again.
fn note_handed_over(app: &AppHandle, item: &QueueItem, comments: &[WorkerComment], told: &Told) -> Result<(), String> {
    with_db(&app.state::<Db>(), |c| db::hand_over_comments(c, item.id, &handed_over_ids(comments, told)))
}

/// The ids of `comments` to record as handed over: none when no one was `told`, so the next poll tries again.
pub(super) fn handed_over_ids(comments: &[WorkerComment], told: &Told) -> Vec<String> {
    if *told == Told::Nobody {
        return Vec::new();
    }
    comments.iter().map(|c| c.id.clone()).collect()
}

/// Who `tell_or_requeue` gave its message to.
#[derive(Debug, PartialEq)]
pub(super) enum Told {
    /// The item's worker, which still runs.
    Worker,
    /// The item's next worker: the item is back in the queue.
    NextWorker,
    /// No one: another item's worker is on the branch, or queued for it.
    Nobody,
}

/// Gives `message`, about `item`'s open pull request, to its worker when its pane is in `live`; otherwise puts the item back
/// in the queue for a new worker, with `head` as the commit whose failed checks were told, unless another item's worker is on
/// the branch (`works_on_branch_of`) or queued for it, which may fix it itself: the next poll looks again.
pub(super) fn tell_or_requeue(app: &AppHandle, item: &QueueItem, live: &std::collections::HashSet<String>, message: &str, head: &str) -> Result<Told, String> {
    let db = app.state::<Db>();
    // What a nested ticket needs goes to its bundle's worker while that runs.
    let agent = with_db(&db, |c| Ok(agent_of(c, item.clone())))?;
    let pane = agent.worker_pane.as_deref().unwrap_or_default();
    if live.contains(pane) {
        tmux::send_auto(pane, &[], &format!("{message} Do not write the report again."))?;
        return Ok(Told::Worker);
    }
    if another_has_the_branch(&with_db(&db, db::all_queue_items)?, item) {
        return Ok(Told::Nobody);
    }
    record_usage(app, item);
    with_db(&db, |c| db::requeue_checks(c, item.id, head, message))?;
    nudge();
    Ok(Told::NextWorker)
}

/// Whether another of `items` is queued for the branch of `item`, or its worker is on it.
pub(super) fn another_has_the_branch(items: &[QueueItem], item: &QueueItem) -> bool {
    items.iter().any(|other| other.state == "queued" && same_branch(other, item) || works_on_branch_of(other, item))
}
