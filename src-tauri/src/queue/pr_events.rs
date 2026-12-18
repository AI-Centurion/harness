//! Acting on a pull request's changes: follow-ups, closing and archiving its item, and failures.

use super::*;

/// Records what pull request `pr` of `item`, in `folder`, shows: a conflict that started or cleared, the checks run
/// once its checks end (`checks`), and the head branch when a worker opened its own pull request
/// from another's branch.
pub(super) fn note_pr_changes(
    app: &AppHandle,
    folder: &str,
    item: &QueueItem,
    pr: &Value,
    checks: &Value,
) -> Result<(), String> {
    let db = app.state::<Db>();
    if let Some(event) = conflict_event(
        pr,
        with_db(&db, |c| {
            db::last_event(c, item.id, &["conflict", "conflict_cleared"])
        })?
        .as_deref(),
    ) {
        with_db(&db, |c| db::add_event(c, item.id, event, None))?;
    }
    if matches!(checks["state"].as_str(), Some("passed" | "failed")) {
        if let Err(e) = record_checks_run(
            app,
            folder,
            item.id,
            pr["headRefOid"].as_str().unwrap_or_default(),
        ) {
            eprintln!("queue: item {}: checks: {e}", item.id);
        }
    }
    if let Some(head_branch) = changed_head_branch(pr, item) {
        with_db(&db, |c| db::set_branch(c, item.id, head_branch))?;
    }
    Ok(())
}

/// Adds what `item`'s pull request `pr` (`number`, in `folder`) calls for: for an open pull request of a code-quality
/// item (its Code quality menu's), its merge into the branch it cleans once its checks pass (`merge_when_ready`), after which
/// the next poll sees it merged and archives the item.
pub(super) fn add_pr_follow_ups(
    app: &AppHandle,
    folder: &str,
    item: &QueueItem,
    number: i64,
    pr: &Value,
) -> Result<(), String> {
    if merges_itself(item, pr) {
        merge_when_ready(app, folder, number, pr)?;
    }
    Ok(())
}

/// Whether `pr` is the open pull request of code-quality item `item`, which Harness merges once its checks pass, unless the
/// item's pull requests wait for the user (`no_automerge`).
pub(super) fn merges_itself(item: &QueueItem, pr: &Value) -> bool {
    is_code_quality(item.kind.as_deref()) && !item.no_automerge && pr["state"] == "OPEN"
}

/// Closes `item`'s worker in `pane` (empty for none) and archives the item.
pub(super) fn archive_checked_item(
    app: &AppHandle,
    item: &QueueItem,
    pane: &str,
) -> Result<(), String> {
    if !pane.is_empty() {
        let _ = tmux::kill_pane(pane);
    }
    record_usage(app, item);
    with_db(&app.state::<Db>(), |c| {
        db::archive_queue_item(c, item.id, false)
    })?;
    remove_brief(app, item.id);
    CHECKED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&item.id);
    Ok(())
}

/// Adds to item `id`'s brief that its pull request `number` (`pr`) was closed without a merge, so a retry's worker knows.
pub(super) fn note_closed_pr(
    app: &AppHandle,
    id: i64,
    number: i64,
    pr: &Value,
) -> Result<(), String> {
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

/// Tells `item`'s worker that the checks (`checks`) of its pull request `pr` (`number`) failed when its
/// pane is in `live`; otherwise puts the item back in the queue for a new worker.
pub(super) fn report_failure(
    app: &AppHandle,
    item: &QueueItem,
    number: i64,
    live: &std::collections::HashSet<String>,
    pr: &Value,
    checks: &Value,
) -> Result<(), String> {
    let head = pr["headRefOid"].as_str().unwrap_or_default();
    let failing: Vec<&str> = checks["failing"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f.as_str())
        .collect();
    let failure = prompts::fill(
        CHECKS_FAILED,
        &[
            ("number", &number.to_string()),
            ("failing", &failing.join(", ")),
        ],
    );
    let pane = item.worker_pane.as_deref().unwrap_or_default();
    let db = app.state::<Db>();
    if live.contains(pane) {
        tmux::send_auto(
            pane,
            &[],
            &format!("{failure} Do not write the report again."),
        )?;
        with_db(&db, |c| {
            db::saw_checks(c, item.id, pr["url"].as_str().unwrap_or_default(), head)
        })?;
    } else {
        record_usage(app, item);
        with_db(&db, |c| db::requeue_checks(c, item.id, head, &failure))?;
        nudge();
    }
    Ok(())
}
