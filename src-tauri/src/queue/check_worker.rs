//! Checking a worker's report and acting on what it says.

use super::*;

/// Acts on a working item's report: `done` with a pull request number keeps the worker while the checks run
/// (`check_pr`), `done` without one closes the worker and puts the item in review (a conflict or checks item is archived), `brief wrong` closes the worker, puts the
/// item in Clarify and opens a conversation with the user on it, anything else closes the worker and sends the item back to the
/// triager with the report. With no report, an item whose pane is gone starts again, up to db::WORK_ATTEMPTS times.
pub(super) fn check_worker(
    app: &AppHandle,
    projects: &[db::Project],
    item: &QueueItem,
    live: &std::collections::HashSet<String>,
) -> Result<(), String> {
    let db = app.state::<Db>();
    if let (Some(lead), None) = (item.lead_id, &item.worker_pane) {
        return with_db(&db, |c| follow_lead(c, item, lead));
    }
    let pane = item.worker_pane.clone().unwrap_or_default();
    let path = report_path(app, item.id)?;
    let Ok(report) = std::fs::read_to_string(&path) else {
        if !live.contains(&pane) {
            remove_worker_files(app, item.id);
            record_usage(app, item);
            let error = "The worker stopped without writing its report, twice. Its page shows how far it got.";
            with_db(&db, |c| db::fail_work(c, item.id, "working", error))?;
        }
        return Ok(());
    };
    let _ = std::fs::remove_file(&path);
    let done = report.lines().next().is_some_and(|l| l.trim() == "done");
    if sends_back_done(
        done,
        live.contains(&pane),
        item.worktree.as_deref(),
        &crate::git::dirty,
    ) {
        let worktree = item.worktree.as_deref().unwrap_or_default();
        return tmux::send_auto(
            &pane,
            &[],
            &prompts::fill(
                DIRTY_DONE,
                &[("worktree", worktree), ("report", &path.to_string_lossy())],
            ),
        );
    }
    record_usage(app, item);
    if done {
        with_db(&db, |c| db::save_report(c, item.id, report.trim()))?;
    }
    remove_worker_files(app, item.id);
    let number = report_prs(&report).first().copied();
    let folder = number
        .and_then(|n| pr_folder(projects, item, &report, n))
        .or_else(|| item.pr_folder.clone())
        .or_else(|| {
            projects
                .iter()
                .find(|p| p.id == item.project_id)
                .and_then(|p| main_folder(app, p).ok())
        });
    with_db(&db, |c| {
        finish_bundle(c, item.id, done, &report, folder.as_deref())
    })?;
    if let (true, Some(number), Some(folder)) = (done, number, folder) {
        with_db(&db, |c| db::await_checks(c, item.id, number, &folder))?;
        return Ok(());
    }
    if done && archives_when_ready(item) {
        return archive_checked_item(app, item, &pane);
    }
    let _ = tmux::kill_pane(&pane);
    if done {
        return with_db(&db, |c| db::review_work(c, item.id));
    }
    with_db(&db, |c| db::add_event(c, item.id, "report", None))?;
    if report
        .lines()
        .next()
        .is_some_and(|l| l.trim() == "brief wrong")
    {
        with_db(&db, |c| db::report_brief_wrong(c, item.id, report.trim()))?;
        crate::commands::queue::start_clarify_talk(app, item.id);
        return Ok(());
    }
    let session = uuid::Uuid::new_v4().to_string();
    with_db(&db, |c| {
        db::report_work(c, item.id, &session, report.trim())
    })?;
    crate::commands::queue::start_triager(app, item.id, &session)
}

/// What a worker whose `done` report came from a working tree with uncommitted files is told (`sends_back_done`).
pub(super) const DIRTY_DONE: &str =
    prompts::text(include_str!("../../../prompts/messages/dirty-done.md"));

/// Whether a `done` report goes back to its worker unread: its pane still runs (`live`) and its working tree
/// `worktree` has uncommitted files (`dirty`, git.rs's in the app), which Harness would stash when it gives the tree to
/// another item.
pub(super) fn sends_back_done(
    done: bool,
    live: bool,
    worktree: Option<&str>,
    dirty: &dyn Fn(&Path) -> bool,
) -> bool {
    done && live
        && worktree
            .map(Path::new)
            .is_some_and(|w| w.is_dir() && dirty(w))
}
