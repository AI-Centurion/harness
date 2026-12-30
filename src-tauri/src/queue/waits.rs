//! Why a project's next item waits: the item ahead of it, or a limit.

use super::*;

/// Why project `project`'s queued items do not start, for its column.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ahead {
    /// The project above it whose queue takes the agents first, and that project's count of items left in its queue.
    Waits(String, usize),
    /// It is below the agent work line: none of its items start.
    BelowLine,
}

/// For project `project`'s column: why its queued items do not start, if a project ahead of it or the agent work line
/// is the reason (`project_ahead`).
pub fn ahead(app: &AppHandle, project: &str) -> Result<Option<Ahead>, String> {
    with_db(&app.state::<Db>(), |c| project_ahead(c, project, &|id| files(app, id)))
}

/// `ahead`, read from the database `c`: `BelowLine` for a project below the agent work line; for one above it that has
/// items queued, none running and none that `to_start` would start now, the first project above it with items.
/// Nothing for a paused project, whose column says so. `files` gives the file lines of an item's brief.
pub(crate) fn project_ahead(c: &rusqlite::Connection, project: &str, files: &dyn Fn(i64) -> Vec<String>) -> Result<Option<Ahead>, String> {
    if paused(c)?.iter().any(|p| p == project) {
        return Ok(None);
    }
    if below_line(c)?.iter().any(|p| p == project) {
        return Ok(Some(Ahead::BelowLine));
    }
    let projects = db::list_projects(c, false)?;
    let items = db::all_queue_items(c)?;
    if !waits_to_start(&items, project) {
        return Ok(None);
    }
    let ids = agent_projects(c, &projects)?;
    let total = agents_at_once(c)?;
    let limits = working_limits(c, &ids, total)?;
    let limit = |p: &str| limits.get(p).copied().unwrap_or(total);
    let holder = holding_project(&ids, &items, project, &limit, total, files);
    Ok(holder.and_then(|(id, n)| projects.into_iter().find(|p| p.id == id).map(|p| Ahead::Waits(p.name, n))))
}

/// Whether project `project` has items queued in `items` and none working, those whose worker runs on GitHub left out:
/// they wait for no limit. Nor do overnight items count as queued: they wait for the night, not for a project above.
pub(super) fn waits_to_start(items: &[QueueItem], project: &str) -> bool {
    let mine = |i: &&QueueItem| i.project_id == project && !runs_on_github(&i.text);
    !items.iter().filter(mine).any(|i| i.state == "working") && items.iter().filter(mine).any(|i| i.state == "queued" && !i.overnight)
}

/// The id of the project in `ids` (the projects that get agents, in order) that project `project` waits for, with its
/// count of items left: when `to_start` with these limits would start none of `project`'s items, the first project
/// above it that has items that hold. Nothing when one of its items would start on this Mac, or no project above it has items.
pub(super) fn holding_project(ids: &[String], items: &[QueueItem], project: &str, limit: &dyn Fn(&str) -> usize, total: usize, files: &dyn Fn(i64) -> Vec<String>) -> Option<(String, usize)> {
    let picked = to_start(ids, items, limit, total, false, files).0;
    if items.iter().any(|i| i.project_id == project && !runs_on_github(&i.text) && picked.contains(&i.id)) {
        return None;
    }
    let above = &ids[..ids.iter().position(|p| p == project)?];
    above.iter().find(|p| holding_count(items, p) > 0).map(|p| (p.clone(), holding_count(items, p)))
}
