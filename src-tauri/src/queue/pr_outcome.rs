//! What a pull request's state and checks mean for its item.

use super::*;

/// How often a kept worker's pull request is read with `gh`.
pub(super) const CHECKS_EVERY: Duration = Duration::from_secs(30);
pub(super) static CHECKED: LazyLock<Mutex<HashMap<i64, Instant>>> = LazyLock::new(Mutex::default);

/// `check_pr` reads a kept worker's pull request. The pure helpers below decide from `gh pr view`'s JSON and the item
/// (`conflict_event`, `changed_head_branch`, `merges_itself`, `pr_outcome`); `check_pr` and the
/// functions after it only fetch and act. Merged closes the worker and archives the item, except one run on GitHub, which waits in
/// review until the user archives it (`waits_for_archive`); closed closes the worker and
/// stops the item, noting it in the brief; checks passed (or none), not a draft (a checks item does not wait for one to be
/// marked ready: `waits_for_ready`) and no conflict close the worker and put the item in review until the merge (a conflict or checks item run on the Mac with automerge off is archived instead: the pull request's own item waits for the merge). Harness merges the
/// pull request of a code-quality item, or of an item with automerge on, once its checks pass and its worker has finished
/// (`merge_when_ready`; a conflict gets a conflict item instead). Failed checks on a head not yet seen go to the worker
/// as a message, or, if its pane is gone, back to the queue for a new worker. Still running: wait, and an item in
/// review goes back to waiting on its checks.
///
/// What a worker kept for its pull request is told when the checks fail (`report_failure`).
pub(super) const CHECKS_FAILED: &str = prompts::text(include_str!("../../../prompts/messages/checks-failed.md"));

/// The state of the checks on pull request `pr`, as `gh pr view` or `gh pr list` gives it (`crate::git::checks`).
pub(super) fn pr_checks(pr: &Value) -> Value {
    crate::git::checks(pr["statusCheckRollup"].as_array().map_or(&[][..], |v| v), &pr["headRefOid"])
}

/// The event to add when whether pull request `pr` conflicts differs from what the `last` conflict event said:
/// `conflict` or `conflict_cleared`.
pub(super) fn conflict_event(pr: &Value, last: Option<&str>) -> Option<&'static str> {
    let conflict = pr["mergeable"] == "CONFLICTING";
    (conflict != (last == Some("conflict"))).then_some(if conflict { "conflict" } else { "conflict_cleared" })
}

/// Pull request `pr`'s head branch when it is not `item`'s: a worker that opened a pull request of its own from
/// another's branch has it from now on.
pub(super) fn changed_head_branch<'a>(pr: &'a Value, item: &QueueItem) -> Option<&'a str> {
    pr["headRefName"].as_str().filter(|b| !b.is_empty() && item.branch.as_deref() != Some(b))
}

/// What `check_pr` does with an item once it has read its pull request.
#[derive(Debug, PartialEq)]
pub(super) enum PrOutcome {
    /// Merged, or ready (as `Review`) for a conflict or checks item, whose pull request's own item waits for the merge: close
    /// the worker and archive the item.
    Archive,
    /// Merged, for an item that `waits_for_archive`: close the worker; it stays in review and is not read again.
    KeepInReview,
    /// Closed without a merge: close the worker; the item is stopped until the user starts it again.
    Stop,
    /// Open, checks passed (or none), not a draft (`waits_for_ready`) and no conflict: close the worker; the item waits in
    /// review for the merge.
    Review,
    /// Checks running, a failure already told, a draft (`waits_for_ready`) or a conflict: wait; an item in review goes back
    /// to checks.
    Wait,
    /// Checks failed on a head not yet told: tell the worker, or requeue the item.
    Failed,
}

/// Conflict and checks items fix a pull request that has its own item, so they skip review once the work is done. One with
/// automerge on stays, for Harness to merge the pull request once the worker is closed (`add_pr_follow_ups`).
pub(super) fn archives_when_ready(item: &QueueItem) -> bool {
    matches!(item.kind.as_deref(), Some("conflict" | "checks")) && !item.automerge && !waits_for_archive(item)
}

/// An item run on GitHub has no pane on this Mac to watch, so only the user archives it, once they have looked.
fn waits_for_archive(item: &QueueItem) -> bool {
    runs_on_github(&item.text)
}

/// The outcome for `item` of pull request `pr` with checks `checks` (`pr_checks`).
pub(super) fn pr_outcome(pr: &Value, checks: &Value, item: &QueueItem) -> PrOutcome {
    match pr["state"].as_str() {
        Some("MERGED") => if waits_for_archive(item) { PrOutcome::KeepInReview } else { PrOutcome::Archive },
        Some("CLOSED") => PrOutcome::Stop,
        _ if matches!(checks["state"].as_str(), Some("passed" | "none")) && !waits_for_ready(pr, item) && pr["mergeable"] != "CONFLICTING" => {
            if archives_when_ready(item) { PrOutcome::Archive } else { PrOutcome::Review }
        }
        _ if checks["state"] == "failed" && item.checks_head.as_deref() != Some(pr["headRefOid"].as_str().unwrap_or_default()) => PrOutcome::Failed,
        _ => PrOutcome::Wait,
    }
}

/// Whether `item` waits for its pull request `pr` to be marked ready: a draft holds its item, except a checks item, whose
/// work is done once the checks pass. It leaves the draft as it was, for the pull request's own item or the user.
fn waits_for_ready(pr: &Value, item: &QueueItem) -> bool {
    pr["isDraft"] == true && item.kind.as_deref() != Some("checks")
}
