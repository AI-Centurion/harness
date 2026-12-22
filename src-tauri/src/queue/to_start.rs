//! Which queued items start next, project by project, with overnight items held for the night.

use super::*;

/// Items that hold lower projects back until they leave the queue: any state but a conversation or an item it proposed
/// that the user has not added yet. Overnight items do not, so that a running one does not stop the next one at night.
pub(super) fn holds(i: &QueueItem) -> bool {
    // A `merged` clean-up saved before Harness cleaned up after merges itself never starts, so it holds nothing. A
    // nested ticket holds nothing of its own: its lead holds for the bundle.
    i.lead_id.is_none()
        && !matches!(i.state.as_str(), "talking" | "proposed" | "clarify")
        && !i.overnight
        && i.kind.as_deref() != Some("merged")
}

/// The local hours, from `NIGHT_START` up to `NIGHT_END`, in which an overnight item may start.
pub(super) const NIGHT_START: i32 = 3;
pub(super) const NIGHT_END: i32 = 7;

/// Whether the local time is inside the night window.
pub(super) fn night() -> bool {
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    !unsafe { libc::localtime_r(&t, &mut tm) }.is_null()
        && (NIGHT_START..NIGHT_END).contains(&tm.tm_hour)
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
/// do not. An overnight item takes no place in the order until it runs: when `night` is true and no project has an item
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
    let busy: Vec<&QueueItem> = items
        .iter()
        .filter(|i| i.state == "working" && i.lead_id.is_none())
        .collect();
    let triaging_nested = |i: &QueueItem| {
        items
            .iter()
            .any(|n| n.lead_id == Some(i.id) && n.state == "triaging")
    };
    let can_start = |i: &QueueItem, picked: &[&QueueItem]| {
        starts_beside(i, &busy, picked, limit(&i.project_id), total, files) && !triaging_nested(i)
    };
    let Some(first) = projects.iter().find(|p| holding_count(items, p) > 0) else {
        return (
            pick_overnight_item(projects, items, night, &can_start),
            None,
        );
    };
    let mut picked: Vec<&QueueItem> = Vec::new();
    for project in projects {
        pick_project_items(
            items.iter().filter(|i| &i.project_id == project),
            &mut picked,
            &can_start,
        );
    }
    (
        picked.iter().map(|i| i.id).collect(),
        Some((first.clone(), holding_count(items, first))),
    )
}

/// How many of project `project`'s items `holds`.
pub(super) fn holding_count(items: &[QueueItem], project: &str) -> usize {
    items
        .iter()
        .filter(|i| i.project_id == project && holds(i))
        .count()
}

/// Whether queued item `i` may start in `to_start` beside the `busy` and `picked` items: fewer than `total` of them
/// and fewer than `limit` of its own project's.
pub(super) fn starts_beside(
    i: &QueueItem,
    busy: &[&QueueItem],
    picked: &[&QueueItem],
    limit: usize,
    total: usize,
    files: &dyn Fn(i64) -> Vec<String>,
) -> bool {
    let own = busy
        .iter()
        .chain(picked)
        .filter(|b| b.project_id == i.project_id)
        .count();
    i.state == "queued" && i.lead_id.is_none() && !i.paused && busy.len() + picked.len() < total && own < limit && !busy.iter().chain(picked).any(|b| same_part(&files(i.id), &files(b.id)))
        // A clean-up item saved before Harness cleaned up after merges itself never starts.
        && i.kind.as_deref() != Some("merged")
}

/// With no project holding the queue: at `night`, the first overnight queued item (project order, then queue order),
/// if it can start; otherwise nothing.
pub(super) fn pick_overnight_item(
    projects: &[String],
    items: &[QueueItem],
    night: bool,
    can_start: &dyn Fn(&QueueItem, &[&QueueItem]) -> bool,
) -> Vec<i64> {
    if !night {
        return Vec::new();
    }
    let next = projects.iter().find_map(|p| {
        items.iter().find(|i| {
            &i.project_id == p && i.overnight && i.state == "queued" && i.lead_id.is_none()
        })
    });
    next.filter(|i| can_start(i, &[]))
        .map(|i| i.id)
        .into_iter()
        .collect()
}

/// Whether item `i` takes a place in a project's order. A conversation, an item it proposed that the user has not added
/// yet, an item waiting for the user's answers, an overnight item not yet running, and a nested ticket, whose lead takes
/// the bundle's place, take none.
pub(super) fn takes_place(i: &QueueItem) -> bool {
    i.lead_id.is_none()
        && !matches!(i.state.as_str(), "talking" | "proposed" | "clarify")
        && !(i.overnight && i.state != "working")
}

/// Walks one project's `items` in order, adding to `picked` each that `can_start`, until a draft (`triaging`) or held
/// (`hold`) item stops the rest.
pub(super) fn pick_project_items<'a>(
    items: impl Iterator<Item = &'a QueueItem>,
    picked: &mut Vec<&'a QueueItem>,
    can_start: &dyn Fn(&QueueItem, &[&QueueItem]) -> bool,
) {
    for i in items.filter(|i| takes_place(i)) {
        if matches!(i.state.as_str(), "triaging" | "hold") {
            break;
        }
        if can_start(i, picked) {
            picked.push(i);
        }
    }
}
