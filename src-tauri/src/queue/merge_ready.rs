//! Which pull requests are ready to merge: no queue item is still working on their branch.

use super::*;

/// The branches of project `project`'s queue items that hold their pull request back from merging (`ready_to_merge`):
/// a worker on it (`working`, or `checks` while its checks run), or an item still open (`review` or `talking`) whose
/// live code-quality item (its Code quality menu's) has not finished; and the pull request of each live code-quality
/// item, which no queue item may have opened; and the branch of each pull request stacked on a lead not yet merged
/// (`waits_for_stacked_lead`); and the branch of each item whose pull request waited
/// for the user's answer when it was last checked (`waiting_for_answer`). `items` is every unarchived item (`db::all_queue_items`).
pub(crate) fn busy_branches<'a>(items: &'a [QueueItem], project: &str) -> Vec<&'a str> {
    let deklonked = |id: i64| items.iter().any(|d| is_code_quality(d.kind.as_deref()) && d.parent_id == Some(id));
    let busy = |i: &QueueItem| match i.state.as_str() {
        "working" | "checks" => true,
        "review" | "talking" => deklonked(i.id),
        _ => false,
    } || waits_for_stacked_lead(items, i)
        || waiting_for_answer(i.id);
    let ours = items.iter().filter(|i| i.project_id == project);
    let deklonking = ours.clone().filter(|i| is_code_quality(i.kind.as_deref())).flat_map(|i| i.merged_prs.iter().map(|p| p.branch.as_str()));
    ours.filter(|i| busy(i)).filter_map(|i| i.branch.as_deref()).chain(deklonking).collect()
}

/// Whether item `i` is a ticket nested under a lead in `items`, not yet merged, with a pull request of its own stacked on
/// the lead's. Only tickets whose worker started before bundles shared their lead's pull request (shared_pr.rs) have one.
fn waits_for_stacked_lead(items: &[QueueItem], i: &QueueItem) -> bool {
    i.pr_number.is_some() && i.lead_id.is_some_and(|lead| items.iter().any(|l| l.id == lead && l.pr_number != i.pr_number))
}

/// Whether pull request `pr` (as `git::pull_requests` lists it) is ready to merge: open, checks passed (or the repository has
/// none), not a draft, no conflict with the default branch, no review still asked of someone but the `gh` user (`awaitingReview`),
/// no open question for the user in its description (`openQuestion`), no screenshots missing from it (`lacksScreenshots`, once `hold_only_in_production` has seen it), and its branch not in `busy` (`busy_branches`).
pub(crate) fn ready_to_merge(pr: &Value, busy: &[&str]) -> bool {
    pr["state"] != "MERGED"
        && matches!(pr["checks"]["state"].as_str(), Some("passed" | "none"))
        && pr["isDraft"] != true
        && pr["mergeable"] != "CONFLICTING"
        && pr["awaitingReview"] != true
        && pr["openQuestion"] != true
        && pr["lacksScreenshots"] != true
        && !pr["headRefName"].as_str().is_some_and(|b| busy.contains(&b))
}

/// Sets `readyToMerge` (`ready_to_merge`) on each pull request in the list `prs`, which the page and the phone read.
pub(crate) fn mark_ready(prs: &mut Value, busy: &[&str]) {
    for pr in prs.as_array_mut().into_iter().flatten() {
        let ready = ready_to_merge(pr, busy);
        pr["readyToMerge"] = ready.into();
    }
}
