//! How many agents run at once, paused projects, and each project's working limit.

use super::*;

/// The "Agents in parallel" setting: how many workers run at the same time, across all projects.
pub const AGENTS_AT_ONCE: &str = "agents_at_once";

/// The setting's value; until the user sets it, `recommended_agents`.
pub fn agents_at_once(c: &rusqlite::Connection) -> Result<usize, String> {
    if let Some(n) = db::get_setting(c, AGENTS_AT_ONCE)?
        .and_then(|v| v.parse().ok())
        .filter(|&n: &usize| n > 0)
    {
        return Ok(n);
    }
    Ok(recommended_agents(ram_gb()?))
}

/// The installed memory in GB (GiB, as macOS names it).
pub fn ram_gb() -> Result<u64, String> {
    let out = Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .map_err(|e| e.to_string())?;
    let bytes: u64 = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or(0);
    Ok(bytes >> 30)
}

/// One worker per 4 GB of memory, at least one.
pub fn recommended_agents(ram_gb: u64) -> usize {
    (ram_gb / 4).max(1) as usize
}

/// One working tree per 4 GB of free disk space.
pub fn recommended_trees(free_gb: u64) -> usize {
    (free_gb / 4) as usize
}

/// The setting that holds the ids of the projects whose queue is paused, as a JSON list: no new worker starts in them,
/// running ones carry on, and they do not hold lower projects back.
pub(super) const QUEUE_PAUSED: &str = "queue_paused_projects";

pub fn paused(c: &rusqlite::Connection) -> Result<Vec<String>, String> {
    let saved = db::get_setting(c, QUEUE_PAUSED)?;
    Ok(saved
        .map(|v| serde_json::from_str(&v).map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or_default())
}

/// Pauses or resumes project `project`'s queue.
pub fn set_paused(c: &rusqlite::Connection, project: &str, on: bool) -> Result<(), String> {
    let mut list: Vec<String> = paused(c)?.into_iter().filter(|p| p != project).collect();
    if on {
        list.push(project.to_string());
    }
    db::set_setting(
        c,
        QUEUE_PAUSED,
        &serde_json::to_string(&list).map_err(|e| e.to_string())?,
    )
}

/// The ids of the projects below the agent work line (`db::AGENT_LINE_BELOW`): none of their items start.
pub fn below_line(c: &rusqlite::Connection) -> Result<Vec<String>, String> {
    let saved = db::get_setting(c, db::AGENT_LINE_BELOW)?;
    Ok(saved
        .map(|v| serde_json::from_str(&v).map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or_default())
}

/// The ids of the projects in `projects` (in the order of the left-hand list) that get agents: those above the agent
/// work line whose queue is not paused.
pub fn agent_projects(
    c: &rusqlite::Connection,
    projects: &[db::Project],
) -> Result<Vec<String>, String> {
    let (stopped, below) = (paused(c)?, below_line(c)?);
    Ok(projects
        .iter()
        .map(|p| p.id.clone())
        .filter(|p| !stopped.contains(p) && !below.contains(p))
        .collect())
}

/// The setting that, before each project had its own Work in Progress Limit, capped how many queue items of all
/// projects were worked on at a time; a project with no saved limit still starts from it.
pub(super) const WORKING_LIMIT: &str = "queue_working_limit";

/// How many of project `project`'s queue items may be worked on at a time: its saved limit, else the old global one,
/// else `max`; never more than "Agents in parallel" (`max`).
pub fn working_limit(c: &rusqlite::Connection, project: &str, max: usize) -> Result<usize, String> {
    let saved = match db::get_setting(c, &db::working_limit_key(project))? {
        Some(v) => Some(v),
        None => db::get_setting(c, WORKING_LIMIT)?,
    };
    Ok(saved
        .and_then(|v| v.parse().ok())
        .map_or(max, |n: usize| n.min(max)))
}

/// Each project's `working_limit` among `ids`, by id.
pub(super) fn working_limits<'a>(
    c: &rusqlite::Connection,
    ids: &'a [String],
    max: usize,
) -> Result<HashMap<&'a str, usize>, String> {
    ids.iter()
        .map(|p| Ok((p.as_str(), working_limit(c, p, max)?)))
        .collect()
}

/// Saves project `project`'s limit, clamped to `max`; 0 starts none of its items.
pub fn set_working_limit(
    c: &rusqlite::Connection,
    project: &str,
    n: usize,
    max: usize,
) -> Result<(), String> {
    db::set_setting(c, &db::working_limit_key(project), &n.min(max).to_string())
}
