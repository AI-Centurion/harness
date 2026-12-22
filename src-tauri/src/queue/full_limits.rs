//! What stops a project's queue from starting more: agents, working trees and its own limit.

use super::*;

/// The limits that are full while project `project` has an item waiting to start, each as (in use, allowed); None for
/// one with room. The queue's Todo heading shows a sad panda for each.
#[derive(serde::Serialize, Debug, Default, PartialEq)]
pub struct FullLimits {
    /// Workers at work across all projects, against "Agents in parallel".
    pub agents: Option<(usize, usize)>,
    /// This project's workers at work, against its Work in Progress Limit.
    pub wip: Option<(usize, usize)>,
    /// Slots of the pool in use, by queue workers and conversations alike, against its size.
    pub trees: Option<(usize, usize)>,
}

/// What `full_limits` compares against: "Agents in parallel", the project's Work in Progress Limit, and the pool's size.
pub struct Allowed {
    pub agents: usize,
    pub wip: usize,
    pub trees: usize,
}

/// `full_limits` for project `project`, read from Harness's database and the pool. The pool is read after the database
/// lets go, since reading it runs `lsof` and `git`.
pub fn queue_full_limits(app: &AppHandle, project: &str) -> Result<FullLimits, String> {
    let (items, stopped, allowed) =
        with_db(&app.state::<Db>(), |c| full_limits_inputs(c, project))?;
    let home = home(app)?;
    full_limits(&items, project, stopped, &allowed, &|| {
        pool_trees_in_use(&home, &items)
    })
}

/// What `full_limits` takes for project `project` from the database `c`: every item, whether its queue is stopped
/// (paused, or below the agent work line), and its limits.
pub(crate) fn full_limits_inputs(
    c: &rusqlite::Connection,
    project: &str,
) -> Result<(Vec<QueueItem>, bool, Allowed), String> {
    let agents = agents_at_once(c)?;
    let allowed = Allowed {
        agents,
        wip: working_limit(c, project, agents)?,
        trees: pool_size(c)?,
    };
    let stopped = paused(c)?
        .iter()
        .chain(&below_line(c)?)
        .any(|p| p == project);
    Ok((db::all_queue_items(c)?, stopped, allowed))
}

/// Which limits are full among `items` for project `project`: all None when its queue is `stopped` (paused, or below
/// the agent work line) or it has no queued item that could start were there room. `trees_in_use` counts the pool's
/// slots in use; it is asked only when an item waits.
pub fn full_limits(
    items: &[QueueItem],
    project: &str,
    stopped: bool,
    allowed: &Allowed,
    trees_in_use: &dyn Fn() -> Result<usize, String>,
) -> Result<FullLimits, String> {
    let waits = |i: &QueueItem| {
        i.project_id == project
            && i.state == "queued"
            && i.lead_id.is_none()
            && !i.paused
            && !i.overnight
            && i.kind.as_deref() != Some("merged")
    };
    if stopped || !items.iter().any(waits) {
        return Ok(FullLimits::default());
    }
    // A bundle is one worker: the tickets nested under its lead take no place of their own.
    let working: Vec<&QueueItem> = items
        .iter()
        .filter(|i| i.state == "working" && i.lead_id.is_none())
        .collect();
    let own = working.iter().filter(|i| i.project_id == project).count();
    let full = |used: usize, allowed: usize| (used >= allowed).then_some((used, allowed));
    Ok(FullLimits {
        agents: full(working.len(), allowed.agents),
        wip: full(own, allowed.wip),
        trees: full(trees_in_use()?, allowed.trees),
    })
}

/// How many slots of the pool under `home` are in use, by the test a take uses (`take_slot_for`): an item of `items`
/// holds it, or a program runs in it, or it has uncommitted files or commits on no branch.
pub fn pool_trees_in_use(home: &Path, items: &[QueueItem]) -> Result<usize, String> {
    // No item has id 0, so `holder` passes over none.
    crate::git::slots_in_use(&crate::git::pool(home), &|p| holder(items, 0, p))
}
