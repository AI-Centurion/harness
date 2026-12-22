//! Keeping a GitHub issue in step with the queue item made from it with the issue pane's Triage button
//! (commands/issues.rs `triage_issue`): each saved ticket is written into the issue's description, and archiving the
//! item closes the issue. Each runs on a thread of its own; a GitHub failure goes to the log and never holds up the queue.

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

/// Closes the issue item `id` was made from, if any: as not planned when the item was discarded (`deleted`).
pub(crate) fn close_linked_issue(app: &AppHandle, id: i64, deleted: bool) {
    let Some(url) = linked_issue(app, id) else {
        return;
    };
    std::thread::spawn(move || {
        log_failure(
            id,
            harness_core::git::close_issue(&std::env::temp_dir(), &url, None, deleted),
        )
    });
}

fn linked_issue(app: &AppHandle, id: i64) -> Option<String> {
    with_db(&app.state::<Db>(), |c| db::issue_url(c, id)).unwrap_or_else(|e| {
        eprintln!("issues: item {id}: {e}");
        None
    })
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
