//! Whether an item already in a queue keeps `add_finishing` from adding another for the same pull request.

use super::*;

/// The item among one project's `items` that keeps `add_finishing` from adding a `kind` item for pull request `number`
/// in `folder`, that project's copy of the repository (`owner_in_copies` asks it of every copy): one of the same
/// kind for it, or, for checks, any item with the pull request or its branch `branch`, or, for a code-quality step, any
/// code-quality item for it (`quality_item`). None for a `change`. A conflict
/// is taken only by a conflict item that can still act on it (`acts`): one that finished, or waits on its checks or in
/// review with no worker, is passed over, and a new item is added.
pub(super) fn taken_by<'a>(
    items: &'a [QueueItem],
    kind: &str,
    folder: &str,
    number: i64,
    branch: &str,
) -> Option<&'a QueueItem> {
    if kind == "change" {
        return None;
    }
    if is_code_quality(Some(kind)) {
        return quality_item(items, folder, number);
    }
    let same_pr = |i: &&QueueItem| covers(i, folder, number);
    items
        .iter()
        .filter(same_pr)
        .find(|i| {
            i.kind.as_deref() == Some(kind) && (kind != "conflict" || acts(i)) || kind == "checks"
        })
        .or_else(|| {
            items
                .iter()
                .find(|i| kind == "checks" && i.branch.as_deref() == Some(branch))
        })
}

/// The code-quality item among `items` (queue.rs `CODE_QUALITY`) for pull request `number` in `folder`: one that keeps
/// it in its `merged_prs`, before and after it opens its own pull request.
pub(crate) fn quality_item<'a>(
    items: &'a [QueueItem],
    folder: &str,
    number: i64,
) -> Option<&'a QueueItem> {
    items.iter().find(|i| {
        is_code_quality(i.kind.as_deref())
            && i.pr_folder.as_deref() == Some(folder)
            && i.merged_prs.iter().any(|p| p.number == number)
    })
}

/// Whether item `i` can still act on its pull requests: it has not started yet, or a worker is running on it.
pub(super) fn acts(i: &QueueItem) -> bool {
    match i.state.as_str() {
        "queued" | "triaging" | "hold" | "clarify" => true,
        "working" | "checks" | "review" | "talking" => i.worker_pane.is_some(),
        _ => false,
    }
}

/// The item among `items` whose agent `add_finishing` hands a follow-up for pull request branch `branch` in `folder`
/// instead of adding an item: one on that branch whose agent runs (`runs_agent`) in a pane, in the same copy of the
/// repository: its pull request's folder is `folder`, or `repo_of` (report.rs `repo_folder`) finds `folder` as the
/// main checkout of its working tree. None for an archived item, one whose agent ended, or one on another branch.
pub(super) fn branch_agent<'a>(
    items: &'a [QueueItem],
    folder: &str,
    branch: &str,
    repo_of: impl Fn(&QueueItem) -> Option<String>,
) -> Option<&'a QueueItem> {
    let same_copy = |i: &QueueItem| {
        i.pr_folder.as_deref() == Some(folder) || repo_of(i).as_deref() == Some(folder)
    };
    // A ticket nested under a lead has the bundle's worker, which runs in the lead's pane.
    items
        .iter()
        .filter(|i| {
            !branch.is_empty()
                && i.branch.as_deref() == Some(branch)
                && runs_agent(i)
                && same_copy(i)
        })
        .find_map(|i| agent_item(items, i))
}
