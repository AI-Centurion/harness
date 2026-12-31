//! Running a bundle (db/bundles.rs): its lead's worker does the tickets nested under it too, on the lead's branch and in
//! its pull request, and each ticket follows that worker until the pull request is open (shared_pr.rs after that).

use super::*;

/// The tickets nested under lead `lead` that its worker does with it: those waiting in Todo. One that already has a pull
/// request (shared_pr.rs) stays in the bundle; any other leaves it.
pub(super) fn waiting_nested(db: &Db, lead: &QueueItem) -> Result<Vec<QueueItem>, String> {
    let nested = with_db(db, |c| db::nested_items(c, lead.id))?;
    let (waiting, others): (Vec<_>, Vec<_>) = nested.into_iter().partition(|n| n.state == "queued");
    with_db(db, |c| others.iter().filter(|n| n.pr_number.is_none()).try_for_each(|n| db::unnest_item(c, n.id)))?;
    if !runs_on_github(&lead.text) {
        return Ok(waiting);
    }
    with_db(db, |c| keep_github_ready(c, waiting))
}

/// The tickets of `bundle` that a worker on a runner can do. Each that cannot be done there (`github_blocker`) goes
/// back to Todo on its own, saying why.
fn keep_github_ready(c: &rusqlite::Connection, bundle: Vec<QueueItem>) -> Result<Vec<QueueItem>, String> {
    let (blocked, ready): (Vec<_>, Vec<_>) = bundle.into_iter().partition(|n| n.github_blocker.is_some());
    for n in &blocked {
        let reason = n.github_blocker.as_deref().unwrap_or_default();
        db::return_nested(c, n.id, &format!("Its lead runs on GitHub, where this ticket cannot be done: {reason}"))?;
    }
    Ok(ready)
}

/// The item whose agent takes messages for `item` among `items`: itself, or, for a ticket nested under a lead with no
/// pane of its own, the lead while the bundle's worker runs. None when neither has a pane.
pub(super) fn agent_item<'a>(items: &'a [QueueItem], item: &'a QueueItem) -> Option<&'a QueueItem> {
    if item.worker_pane.is_some() {
        return Some(item);
    }
    let lead = item.lead_id?;
    items.iter().find(|l| l.id == lead && runs_agent(l) && l.worker_pane.is_some())
}

/// `agent_item` for item `item`, read from the database `c`: the lead it is nested under, when that runs its agent.
pub(super) fn agent_of(c: &rusqlite::Connection, item: QueueItem) -> QueueItem {
    let lead = item.lead_id.filter(|_| item.worker_pane.is_none()).and_then(|l| db::queue_item(c, l).ok());
    match lead {
        Some(l) if runs_agent(&l) && l.worker_pane.is_some() => l,
        _ => item,
    }
}

/// Moves each ticket of `bundle` (`waiting_nested`) to In progress, once its lead's worker started.
pub(super) fn start_bundle(c: &rusqlite::Connection, bundle: &[QueueItem]) -> Result<(), String> {
    bundle.iter().try_for_each(|n| db::start_nested(c, n.id).map(|_| ()))
}

/// A nested ticket In progress with no pane of its own follows its lead's worker: it waits while the lead works,
/// waits in Todo again when the lead is queued to start again, and leaves the bundle for Todo when the lead stopped
/// without finishing. A lead that finished without saying what became of it sends it back to Todo on its own, with why.
pub(super) fn follow_lead(c: &rusqlite::Connection, item: &QueueItem, lead: i64) -> Result<(), String> {
    let state = db::queue_item(c, lead).map(|l| l.state).unwrap_or_default();
    match state.as_str() {
        "working" => Ok(()),
        "queued" => db::requeue_nested(c, item.id),
        "checks" | "review" => db::return_nested(c, item.id, NOTHING_REPORTED),
        _ => db::unnest_bundle(c, lead),
    }
}

/// Acts on lead `lead`'s report for the tickets its worker did with it: a ticket done in the lead's pull request
/// `lead_pr` (or, from a worker started before bundles shared one, in its own) waits for its checks in `folder`, one
/// the worker could not do goes back to Todo on its own, with why. A report other than `done` (`done` false) sends them
/// all back to Todo, out of the bundle.
pub(super) fn finish_bundle(c: &rusqlite::Connection, lead: i64, done: bool, report: &str, lead_pr: Option<i64>, folder: Option<&str>) -> Result<(), String> {
    if !done {
        return db::unnest_bundle(c, lead);
    }
    for n in db::nested_items(c, lead)?.iter().filter(|n| works_with_lead(n)) {
        finish_nested(c, n.id, nested_outcome(report, n.id, lead_pr), folder)?;
    }
    Ok(())
}

/// Whether nested ticket `n` is In progress with its lead's worker, having no pane of its own.
fn works_with_lead(n: &QueueItem) -> bool {
    n.state == "working" && n.worker_pane.is_none()
}

/// Moves nested ticket `id` on as its lead's report says (`outcome`, from `nested_outcome`): to its checks on the pull
/// request in `folder`, else back to Todo on its own, with why.
fn finish_nested(c: &rusqlite::Connection, id: i64, outcome: Result<i64, String>, folder: Option<&str>) -> Result<(), String> {
    match (outcome, folder) {
        (Ok(number), Some(folder)) => db::await_checks(c, id, number, folder),
        (Ok(_), None) => db::return_nested(c, id, "Harness found no folder for the bundle's pull request."),
        (Err(why), _) => db::return_nested(c, id, &why),
    }
}
