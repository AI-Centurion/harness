//! A ticket its lead's worker did in the lead's pull request (bundles.rs) follows that pull request through its lead:
//! only the lead's `check_pr` reads it, so follow-ups, failure messages and the merge happen once.

use super::*;

/// Whether ticket `n` is nested under `lead` and done in the lead's pull request.
pub(super) fn shares_pr(n: &QueueItem, lead: &QueueItem) -> bool {
    n.lead_id == Some(lead.id) && n.pr_number.is_some() && n.pr_number == lead.pr_number
}

/// The lead whose pull request ticket `item` shares (`shares_pr`), read from `c`; None for a ticket with a pull request
/// of its own.
pub(super) fn shared_pr_lead(c: &rusqlite::Connection, item: &QueueItem) -> Option<QueueItem> {
    let lead = db::queue_item(c, item.lead_id?).ok()?;
    shares_pr(item, &lead).then_some(lead)
}

/// Gives ticket `item`, in `lead`'s pull request, the lead's state: In review with it, back to checks when it goes back
/// to its checks or its worker, stopped when the pull request closed unmerged. Its merge is `finish_shared_pr`.
pub(super) fn follow_shared_pr(c: &rusqlite::Connection, item: &QueueItem, lead: &QueueItem) -> Result<(), String> {
    match (lead.state.as_str(), item.state.as_str()) {
        ("review", "checks") => db::review_checks(c, item.id),
        ("checks" | "working" | "queued", "review") => db::rerun_checks(c, item.id),
        ("stopped", _) => db::stop_checks(c, item.id),
        _ => Ok(()),
    }
}

/// Finishes the tickets in lead `lead`'s pull request `number`, which merged, before the lead itself: each is archived
/// with it, or kept in review with it (`keep_in_review`). Archiving the lead first would take them out of its bundle.
pub(super) fn finish_shared_pr(app: &AppHandle, lead: &QueueItem, number: i64, keep_in_review: bool) -> Result<(), String> {
    let db = app.state::<Db>();
    let shared: Vec<QueueItem> = with_db(&db, |c| db::nested_items(c, lead.id))?.into_iter().filter(|n| shares_pr(n, lead)).collect();
    for n in &shared {
        if keep_in_review {
            with_db(&db, |c| db::keep_merged_in_review(c, n.id, number))?;
        } else {
            archive_checked_item(app, n, "")?;
        }
    }
    Ok(())
}

/// Whether a ticket in lead `lead`'s pull request must not merge by itself (`harness_merges`), such as one whose text
/// says `Automerge: no`: the pull request then waits for the user.
pub(super) fn nested_holds_merge(c: &rusqlite::Connection, lead: &QueueItem) -> Result<bool, String> {
    Ok(db::nested_items(c, lead.id)?.iter().any(|n| shares_pr(n, lead) && !harness_core::queue::harness_merges(n)))
}
