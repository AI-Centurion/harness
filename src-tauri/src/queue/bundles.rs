//! Running a bundle (db/bundles.rs): its lead's worker does the tickets nested under it too, each on a pull request
//! stacked on the lead's, and each ticket follows that worker until its own pull request is open.

use super::*;

/// The tickets nested under lead `lead`, whose worker starts on `lead_branch` in `repo`, each with the branch it works
/// on: the one it has, else a free one named after it. A nested ticket no longer waiting in Todo leaves the bundle.
pub(super) fn bundle_branches(
    db: &Db,
    lead: &QueueItem,
    repo: &Path,
    lead_branch: &str,
) -> Result<Vec<(QueueItem, String)>, String> {
    let nested = with_db(db, |c| db::nested_items(c, lead.id))?;
    let (ready, gone): (Vec<_>, Vec<_>) = nested.into_iter().partition(|n| n.state == "queued");
    with_db(db, |c| {
        gone.iter().try_for_each(|n| db::unnest_item(c, n.id))
    })?;
    let mut taken = vec![lead_branch.to_string()];
    let mut bundle = Vec::new();
    for n in ready {
        let branch = n.branch.clone().unwrap_or_else(|| {
            let base = branch_base(&n);
            (1..)
                .map(|k| {
                    if k == 1 {
                        base.clone()
                    } else {
                        format!("{base}-{k}")
                    }
                })
                .map(|b| free_branch(repo, &b))
                .find(|b| !taken.contains(b))
                .unwrap_or_default()
        });
        taken.push(branch.clone());
        bundle.push((n, branch));
    }
    Ok(bundle)
}

/// The item whose agent takes messages for `item` among `items`: itself, or, for a ticket nested under a lead with no
/// pane of its own, the lead while the bundle's worker runs. None when neither has a pane.
pub(super) fn agent_item<'a>(items: &'a [QueueItem], item: &'a QueueItem) -> Option<&'a QueueItem> {
    if item.worker_pane.is_some() {
        return Some(item);
    }
    let lead = item.lead_id?;
    items
        .iter()
        .find(|l| l.id == lead && runs_agent(l) && l.worker_pane.is_some())
}

/// `agent_item` for item `item`, read from the database `c`: the lead it is nested under, when that runs its agent.
pub(super) fn agent_of(c: &rusqlite::Connection, item: QueueItem) -> QueueItem {
    let lead = item
        .lead_id
        .filter(|_| item.worker_pane.is_none())
        .and_then(|l| db::queue_item(c, l).ok());
    match lead {
        Some(l) if runs_agent(&l) && l.worker_pane.is_some() => l,
        _ => item,
    }
}

/// Moves each ticket of `bundle` (`bundle_branches`) to In progress with its branch, once its lead's worker started.
pub(super) fn start_bundle(
    c: &rusqlite::Connection,
    bundle: &[(QueueItem, String)],
) -> Result<(), String> {
    bundle
        .iter()
        .try_for_each(|(n, branch)| db::start_nested(c, n.id, branch).map(|_| ()))
}

/// A nested ticket In progress with no pane of its own follows its lead's worker: it waits while the lead works,
/// waits in Todo again when the lead is queued to start again, and leaves the bundle for Todo when the lead stopped
/// without finishing. A lead that finished without saying what became of it sends it to Work failed.
pub(super) fn follow_lead(
    c: &rusqlite::Connection,
    item: &QueueItem,
    lead: i64,
) -> Result<(), String> {
    let state = db::queue_item(c, lead).map(|l| l.state).unwrap_or_default();
    match state.as_str() {
        "working" => Ok(()),
        "queued" => db::requeue_nested(c, item.id),
        "checks" | "review" => db::fail_nested(
            c,
            item.id,
            "The bundle's worker reported nothing for this ticket.",
        ),
        _ => db::unnest_bundle(c, lead),
    }
}

/// Acts on lead `lead`'s report for the tickets its worker did with it: a ticket with a pull request in `report` waits
/// for its checks in `folder`, one without goes to Work failed. A report other than `done` (`done` false) sends them all
/// back to Todo, out of the bundle.
pub(super) fn finish_bundle(
    c: &rusqlite::Connection,
    lead: i64,
    done: bool,
    report: &str,
    folder: Option<&str>,
) -> Result<(), String> {
    if !done {
        return db::unnest_bundle(c, lead);
    }
    for n in db::nested_items(c, lead)?
        .iter()
        .filter(|n| n.state == "working" && n.worker_pane.is_none())
    {
        match (nested_outcome(report, n.id), folder) {
            (Ok(number), Some(folder)) => db::await_checks(c, n.id, number, folder)?,
            (Ok(_), None) => db::fail_nested(
                c,
                n.id,
                "Harness found no folder for the bundle's pull requests.",
            )?,
            (Err(why), _) => db::fail_nested(c, n.id, &why)?,
        }
    }
    Ok(())
}
