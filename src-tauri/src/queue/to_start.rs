//! Which queued items start next, project by project, with overnight items held for the night.

use super::*;

/// Items that hold lower projects back until they leave the queue: any state but a conversation or an item it proposed
/// that the user has not added yet. Overnight items do not, so that a running one does not stop the next one at night, nor
/// do items whose worker runs on GitHub, which take no place on this Mac.
pub(super) fn holds(i: &QueueItem) -> bool {
    // A `merged` clean-up saved before Harness cleaned up after merges itself never starts, so it holds nothing. A
    // nested ticket holds nothing of its own: its lead holds for the bundle.
    i.lead_id.is_none() && !matches!(i.state.as_str(), "talking" | "proposed" | "clarify") && !i.overnight && i.kind.as_deref() != Some("merged") && !runs_on_github(&i.text)
}

/// The local hours, from `NIGHT_START` up to `NIGHT_END`, in which an overnight item may start.
pub(super) const NIGHT_START: i32 = 3;
pub(super) const NIGHT_END: i32 = 7;

/// Whether the local time is inside the night window.
pub(super) fn night() -> bool {
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    !unsafe { libc::localtime_r(&t, &mut tm) }.is_null() && (NIGHT_START..NIGHT_END).contains(&tm.tm_hour)
}

/// Which queued items start now, given every item (each project's in queue order), the projects that get agents (above
/// the agent work line and not paused, `agent_projects`) in the order of the left-hand list, and the limits on workers.
/// The projects take free places in that order: the first project's items first, and the places it cannot use pass to
/// the next, and so on down the list. An item starts only while fewer than `total` items of all projects work and fewer
/// than `limit` of its project's own (its Work in Progress Limit) do. Within each project, the items are walked in the
/// user's order and every free place is used: a queued item starts when it is not paused and changes no part of a file
/// that a running item or one started in this pass does; one that cannot is passed over. A bundle (db/bundles.rs) is one
/// item, its lead: the tickets nested under it take no place, and it waits while one of them is still being triaged.
/// A draft (`triaging`) or held (`hold`) item stops every item of its project below it; others, paused ones included,
/// do not. An item whose worker runs on GitHub counts toward no limit, and none of the limits, nor a draft or held item
/// above it, keeps it from starting. An overnight item takes no place in the order until it runs: when `night` is true and no project has an item
/// that holds, the first overnight queued item (project order, then queue order) starts instead. Also returns the first project with an item that
/// holds, and its count of such items.
/// shortcut: workers kept while their checks run (`checks`) take no place, so more panes than the limit may be open;
/// count them if memory runs short. `files` gives the file lines of an item's brief (`same_part`).
pub fn to_start(
    projects: &[String],
    items: &[QueueItem],
    limit: &dyn Fn(&str) -> usize,
    total: usize,
    night: bool,
    files: &dyn Fn(i64) -> Vec<String>,
) -> (Vec<i64>, Option<(String, usize)>) {
    let busy: Vec<&QueueItem> = items.iter().filter(|i| i.state == "working" && i.lead_id.is_none()).collect();
    let triaging_nested = |i: &QueueItem| items.iter().any(|n| n.lead_id == Some(i.id) && n.state == "triaging");
    // A worker kept while its checks run may still push, such as the one that resolves another item's conflicts.
    let kept_on_branch = |i: &QueueItem| items.iter().any(|b| works_on_branch_of(b, i));
    // The tickets nested under an item that starts on GitHub leave its bundle then, so it waits for none of them.
    let can_start = |i: &QueueItem, picked: &[&QueueItem]| starts_beside(i, &busy, picked, limit(&i.project_id), total, files) && !kept_on_branch(i) && (runs_on_github(&i.text) || !triaging_nested(i));
    let mut picked: Vec<&QueueItem> = Vec::new();
    for project in projects {
        pick_project_items(items.iter().filter(|i| &i.project_id == project), &mut picked, &can_start);
    }
    let first = projects.iter().map(|p| (p.clone(), holding_count(items, p))).find(|(_, count)| *count > 0);
    if first.is_none() && night {
        picked.extend(next_overnight_item(projects, items).filter(|i| can_start(i, &picked)));
    }
    (picked.iter().map(|i| i.id).collect(), first)
}

/// How many of project `project`'s items `holds`.
pub(super) fn holding_count(items: &[QueueItem], project: &str) -> usize {
    items.iter().filter(|i| i.project_id == project && holds(i)).count()
}

/// Whether queued item `i` may start in `to_start` beside the `busy` and `picked` items: it changes no part of a file nor
/// a branch that one of them does, and it runs on GitHub or `has_free_place` on this Mac.
pub(super) fn starts_beside(i: &QueueItem, busy: &[&QueueItem], picked: &[&QueueItem], limit: usize, total: usize, files: &dyn Fn(i64) -> Vec<String>) -> bool {
    let mut running = busy.iter().chain(picked);
    i.state == "queued" && i.lead_id.is_none() && !i.paused && (runs_on_github(&i.text) || has_free_place(i, busy, picked, limit, total))
        && !running.any(|b| same_branch(i, b) || same_part(&files(i.id), &files(b.id)))
        // A clean-up item saved before Harness cleaned up after merges itself never starts.
        && i.kind.as_deref() != Some("merged")
}

/// Whether this Mac has a place for item `i` beside the `busy` and `picked` items: fewer than `total` of them run on it,
/// and fewer than `limit` of its own project's.
fn has_free_place(i: &QueueItem, busy: &[&QueueItem], picked: &[&QueueItem], limit: usize, total: usize) -> bool {
    let on_mac: Vec<_> = busy.iter().chain(picked).filter(|b| !runs_on_github(&b.text)).collect();
    on_mac.len() < total && on_mac.iter().filter(|b| b.project_id == i.project_id).count() < limit
}

/// Whether `a` and `b` are two items that push to the same branch, as an item and the one that resolves its pull request's
/// conflicts do; two workers never do so at once. A code-quality item starts from a branch but pushes to one of its own.
pub(super) fn same_branch(a: &QueueItem, b: &QueueItem) -> bool {
    let own_branch = |i: &QueueItem| is_code_quality(i.kind.as_deref());
    a.id != b.id && a.project_id == b.project_id && a.branch.is_some() && a.branch == b.branch && !own_branch(a) && !own_branch(b)
}

/// Whether item `other` has a worker open, at work or kept while its checks run, on the branch of `item`.
pub(super) fn works_on_branch_of(other: &QueueItem, item: &QueueItem) -> bool {
    matches!(other.state.as_str(), "working" | "checks") && other.worker_pane.is_some() && same_branch(other, item)
}

/// The first overnight queued item: project order, then queue order.
fn next_overnight_item<'a>(projects: &[String], items: &'a [QueueItem]) -> Option<&'a QueueItem> {
    projects.iter().find_map(|p| items.iter().find(|i| &i.project_id == p && i.overnight && i.state == "queued" && i.lead_id.is_none()))
}

/// Whether item `i` takes a place in a project's order. A conversation, an item it proposed that the user has not added
/// yet, an item waiting for the user's answers, an overnight item not yet running, and a nested ticket, whose lead takes
/// the bundle's place, take none.
pub(super) fn takes_place(i: &QueueItem) -> bool {
    i.lead_id.is_none() && !matches!(i.state.as_str(), "talking" | "proposed" | "clarify") && !(i.overnight && i.state != "working")
}

/// Walks one project's `items` in order, adding to `picked` each that `can_start`. After a draft (`triaging`) or held
/// (`hold`) item, only those whose worker runs on GitHub do.
pub(super) fn pick_project_items<'a>(items: impl Iterator<Item = &'a QueueItem>, picked: &mut Vec<&'a QueueItem>, can_start: &dyn Fn(&QueueItem, &[&QueueItem]) -> bool) {
    let mut stopped = false;
    for i in items.filter(|i| takes_place(i)) {
        stopped |= matches!(i.state.as_str(), "triaging" | "hold");
        if (!stopped || runs_on_github(&i.text)) && can_start(i, picked) {
            picked.push(i);
        }
    }
}
