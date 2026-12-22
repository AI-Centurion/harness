//! Keeping a GitHub or Jira issue in step with the queue item made from it with its pane's Triage button
//! (commands/issues.rs `triage_issue`, commands/jira/issues.rs `triage_jira_issue`). A GitHub issue takes each saved
//! ticket as its description, and archiving the item closes it. A Jira issue is only marked done, when the item is
//! completed. Each runs on a thread of its own and never holds up the queue: a failure to mark an issue done is kept on
//! the item for the user to see, and any other goes to the log.

use super::*;

/// Writes item `id`'s ticket, just saved by its triager, into the issue it was made from, if any.
pub(crate) fn push_ticket_to_issue(app: &AppHandle, id: i64) {
    let Some(url) = linked_issue(app, id) else {
        return;
    };
    let description = with_db(&app.state::<Db>(), |c| db::queue_item(c, id))
        .ok()
        .and_then(|i| i.description)
        .unwrap_or_default();
    let body = ticket_text(id, &description, &brief(app, id));
    std::thread::spawn(move || log_failure(id, harness_core::git::set_issue_body(&url, &body)));
}

/// Closes the GitHub issue item `id` was made from, if any, as not planned when the item was discarded (`deleted`), and
/// marks its Jira issue done unless it was. A discarded item leaves its Jira issue as it is.
pub(crate) fn close_linked_issue(app: &AppHandle, id: i64, deleted: bool) {
    if let Some(url) = linked_issue(app, id) {
        let app = app.clone();
        std::thread::spawn(move || {
            let closed = harness_core::git::close_issue(&std::env::temp_dir(), &url, None, deleted);
            if deleted {
                log_failure(id, closed);
            } else {
                keep_failure(&app.state::<Db>(), id, closed);
            }
        });
    }
    if deleted {
        return;
    }
    let Some(url) =
        with_db(&app.state::<Db>(), |c| db::jira_url(c, id)).unwrap_or_else(|e| no_link(id, &e))
    else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        let db = app.state::<Db>();
        keep_failure(&db, id, mark_jira_issue_done(&db, &url));
    });
}

fn mark_jira_issue_done(db: &Db, url: &str) -> Result<(), String> {
    let login = crate::jira::login(db)?;
    let key = harness_core::jira::issue_key(&login.account.site, url)?;
    harness_core::jira::mark_done(&login, key)
}

/// Keeps on item `id` why its issue could not be marked done (db `issue_errors`).
pub(super) fn keep_failure(db: &Db, id: i64, done: Result<(), String>) {
    if let Err(e) = done {
        log_failure(id, with_db(db, |c| db::set_issue_error(c, id, &e)));
        log_failure(id, Err(e));
    }
}

fn no_link(id: i64, error: &str) -> Option<String> {
    eprintln!("issues: item {id}: {error}");
    None
}

fn linked_issue(app: &AppHandle, id: i64) -> Option<String> {
    with_db(&app.state::<Db>(), |c| db::issue_url(c, id)).unwrap_or_else(|e| no_link(id, &e))
}

fn log_failure(id: i64, done: Result<(), String>) {
    if let Err(e) = done {
        eprintln!("issues: item {id}: {e}");
    }
}

/// An issue's description for ticket `id`: the ticket's description and brief, then a link to the ticket.
pub(super) fn ticket_text(id: i64, description: &str, brief: &str) -> String {
    let parts: Vec<&str> = [description.trim(), brief.trim()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
    format!(
        "{}\n\n---\nHarness ticket [T{id}]({QUEUE_LINK}{id})\n",
        parts.join("\n\n")
    )
}
