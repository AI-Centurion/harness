//! Checking an item's pull request, at most every 30 seconds.

use super::*;

/// Reads `item`'s pull request every `CHECKS_EVERY` and acts on it: fetch (`current_pr_folder`, `view_pr`), record
/// (`note_pr_changes`, `note_waiting_for_answer`, `add_pr_follow_ups`), decide (`pr_outcome`), act. A pull request that lacks
/// screenshots stays with its worker while that adds them (`worker_adds_screenshots`), and one with new comments while
/// the worker answers them (`comments_for_worker`, `report_comments`); both hold its merge meanwhile. A ticket done in
/// its lead's pull request takes the lead's state instead (shared_pr.rs).
pub(super) fn check_pr(app: &AppHandle, projects: &[db::Project], item: &QueueItem, live: &std::collections::HashSet<String>) -> Result<(), String> {
    let db = app.state::<Db>();
    if let Some(lead) = with_db(&db, |c| Ok(shared_pr_lead(c, item)))? {
        return with_db(&db, |c| follow_shared_pr(c, item, &lead));
    }
    if !due_for_check(item.id) {
        return Ok(());
    }
    // In review without a pull request: nothing to read.
    let (Some(number), Some(folder)) = (item.pr_number, item.pr_folder.as_deref()) else { return Ok(()) };
    let folder = current_pr_folder(app, projects, item, number, folder)?;
    let pr = view_pr(&folder, number)?;
    let checks = pr_checks(&pr);
    note_pr_changes(app, &folder, item, &pr, &checks)?;
    let waits_for_answer = note_waiting_for_answer(app, item, &pr)?;
    let lacks_screenshots = lacks_screenshots(projects, item, &folder, &pr);
    let comments = comments_for_worker(app, &folder, item, number, &pr);
    let answering = comments.awaiting_answer && worker_is_busy(app, projects, &with_db(&db, |c| Ok(agent_of(c, item.clone())))?, live)?;
    let held_for_comments = !comments.new.is_empty() || answering;
    hold_auto_merge(app, item, &folder, number, &pr, lacks_screenshots || held_for_comments)?;
    let nested_holds = with_db(&db, |c| nested_holds_merge(c, item))?;
    add_pr_follow_ups(app, &folder, item, number, &pr, waits_for_answer || lacks_screenshots || held_for_comments || nested_holds)?;
    let pane = item.worker_pane.as_deref().unwrap_or_default();
    let outcome = pr_outcome(&pr, &checks, item);
    if matches!(outcome, PrOutcome::Review | PrOutcome::Wait) {
        if worker_adds_screenshots(app, projects, item, number, &pr, lacks_screenshots, live)? {
            return Ok(());
        }
        // The worker keeps the item while it answers; one whose turn ended without replying does not.
        if report_comments(app, item, number, live, &comments.new)? != Told::Nobody || answering {
            return Ok(());
        }
    }
    match outcome {
        PrOutcome::Archive => {
            restack_bundle(app, item, &folder, &pr)?;
            finish_shared_pr(app, item, number, false)?;
            return archive_checked_item(app, item, pane);
        }
        PrOutcome::KeepInReview => {
            restack_bundle(app, item, &folder, &pr)?;
            finish_shared_pr(app, item, number, true)?;
            close_worker(app, item, pane);
            CHECKED.lock().unwrap_or_else(|e| e.into_inner()).remove(&item.id);
            return with_db(&db, |c| db::keep_merged_in_review(c, item.id, number));
        }
        PrOutcome::Stop => {
            close_worker(app, item, pane);
            CHECKED.lock().unwrap_or_else(|e| e.into_inner()).remove(&item.id);
            note_closed_pr(app, item.id, number, &pr)?;
            return with_db(&db, |c| db::stop_checks(c, item.id));
        }
        PrOutcome::Review if item.state != "review" => {
            close_worker(app, item, pane);
            with_db(&db, |c| db::review_checks(c, item.id))?;
        }
        PrOutcome::Wait if item.state == "review" => with_db(&db, |c| db::rerun_checks(c, item.id))?,
        _ => {}
    }
    // A pull request just opened: save its view now, so it opens at once when clicked.
    if item.pr_url.is_none() {
        crate::commands::prs::prefetch_pr_view(app, &folder, number as u32);
    }
    if outcome == PrOutcome::Failed {
        return report_failure(app, item, number, live, &pr, &checks, &comments.new);
    }
    let url = pr["url"].as_str().unwrap_or_default();
    if item.pr_url.as_deref() != Some(url) {
        with_db(&app.state::<Db>(), |c| db::saw_checks(c, item.id, url, item.checks_head.as_deref().unwrap_or_default()))?;
    }
    Ok(())
}

/// Whether `CHECKS_EVERY` has passed since item `id`'s pull request was last read; if so, notes that it is read now.
pub(super) fn due_for_check(id: i64) -> bool {
    let mut checked = CHECKED.lock().unwrap_or_else(|e| e.into_inner());
    if checked.get(&id).is_some_and(|t| t.elapsed() < CHECKS_EVERY) {
        return false;
    }
    checked.insert(id, Instant::now());
    true
}

/// The folder `gh` reads `item`'s pull request `number` in, stored as `folder`. Corrects a folder stored before
/// `check_worker` read it from the working tree or the report's link.
pub(super) fn current_pr_folder(app: &AppHandle, projects: &[db::Project], item: &QueueItem, number: i64, folder: &str) -> Result<String, String> {
    let report = item.worker_report.as_deref().unwrap_or_default();
    let Some(moved) = pr_folder(projects, item, report, number).filter(|f| f != folder) else { return Ok(folder.to_string()) };
    with_db(&app.state::<Db>(), |c| db::set_pr_folder(c, item.id, &moved))?;
    Ok(moved)
}

/// Pull request `number` in `folder`, with the fields `check_pr` reads, as `gh pr view` gives it.
pub(super) fn view_pr(folder: &str, number: i64) -> Result<Value, String> {
    let fields = "number,state,url,title,body,files,changedFiles,autoMergeRequest,baseRefName,headRefName,headRefOid,statusCheckRollup,mergeable,isDraft";
    let out = crate::git::run("gh", Path::new(folder), &["pr", "view", &number.to_string(), "--json", fields])?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}
