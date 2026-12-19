//! Work by day across projects, for the global metrics pane, all from the database: pull requests merged and the
//! lines they changed (copied from GitHub by merged_sync.rs), queue items finished, and the average size of a prompt
//! the proxy relayed. Days are UTC, as the project metrics' are.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use crate::{db, git};

/// One day's figures. `avg_prompt_bytes` is the average size of the day's `prompts` as sessions sent them, before
/// trimming; `avg_trimmed_prompt_bytes` as the proxy sent them on, after it.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct GlobalDay {
    pub day: String,
    pub prs: i64,
    pub lines: i64,
    pub tickets: i64,
    pub prompts: i64,
    pub avg_prompt_bytes: f64,
    pub avg_trimmed_prompt_bytes: f64,
}

/// Every day from the first with any figure to the last; the repositories whose last sync failed, each with why; and
/// those whose merged pull requests have not been copied yet.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct GlobalMetrics {
    pub days: Vec<GlobalDay>,
    pub unread: Vec<String>,
    pub importing: Vec<String>,
}

/// The folders of project `project`, or of every project, archived ones too, each once.
pub fn folders(c: &Connection, project: Option<&str>) -> Result<Vec<String>, String> {
    let projects = db::list_projects(c, true)?
        .into_iter()
        .filter(|p| project.is_none_or(|id| p.id == id));
    let mut folders: Vec<String> = projects
        .flat_map(|p| p.project_contexts.into_iter().map(|f| f.path))
        .collect();
    folders.sort();
    folders.dedup();
    Ok(folders)
}

/// The GitHub repositories (`owner/name`, lower case) of `folders`, each with one of its folders, read from each
/// folder's `origin` remote without asking GitHub; a folder with no `origin` has none.
pub fn repos_of(folders: &[String]) -> BTreeMap<String, String> {
    let mut repos = BTreeMap::new();
    for f in folders {
        if let Some(repo) = git::origin_owner_name(Path::new(f)) {
            repos
                .entry(repo.to_lowercase())
                .or_insert_with(|| f.clone());
        }
    }
    repos
}

/// What the database holds for the figures of `repos` and project `project` (None for all): merged pull requests by
/// day, finished items by day, prompt sizes by day, which belong to no project and so are the same for every filter,
/// and where each repository's sync stands.
pub struct Recorded {
    pub merged: Vec<db::MergedDay>,
    pub tickets: Vec<(String, i64)>,
    pub prompts: Vec<db::PromptSizeDay>,
    pub syncs: Vec<db::MergedSync>,
}

/// Reads `Recorded` from the database.
pub fn recorded(
    c: &Connection,
    project: Option<&str>,
    repos: &[String],
) -> Result<Recorded, String> {
    Ok(Recorded {
        merged: db::merged_per_day(c, repos)?,
        tickets: db::finished_per_day(c, project)?,
        prompts: db::prompt_sizes_per_day(c)?,
        syncs: db::merged_syncs(c, repos)?,
    })
}

/// The pane's figures from `r`, with the days between filled in by `days_between` (`db::days_between`).
pub fn metrics(
    r: Recorded,
    days_between: impl FnOnce(&str, &str) -> Result<Vec<String>, String>,
) -> Result<GlobalMetrics, String> {
    let days = by_day(&r, days_between)?;
    let unread = r
        .syncs
        .iter()
        .filter_map(|s| Some(format!("{}: {}", s.repo, s.error.as_deref()?)))
        .collect();
    let importing = r
        .syncs
        .into_iter()
        .filter(|s| s.synced_day.is_none() && s.error.is_none())
        .map(|s| s.repo)
        .collect();
    Ok(GlobalMetrics {
        days,
        unread,
        importing,
    })
}

/// The figures by day, every day from the first to the last given by `days_between`.
fn by_day(
    r: &Recorded,
    days_between: impl FnOnce(&str, &str) -> Result<Vec<String>, String>,
) -> Result<Vec<GlobalDay>, String> {
    let mut days: BTreeMap<String, GlobalDay> = BTreeMap::new();
    for m in &r.merged {
        let d = on(&mut days, &m.day);
        (d.prs, d.lines) = (m.prs, m.lines);
    }
    for (day, n) in &r.tickets {
        on(&mut days, day).tickets = *n;
    }
    for p in &r.prompts {
        let d = on(&mut days, &p.day);
        (d.prompts, d.avg_prompt_bytes, d.avg_trimmed_prompt_bytes) =
            (p.count, p.avg_in, p.avg_out);
    }
    let (Some(first), Some(last)) = (
        days.keys().next().cloned(),
        days.keys().next_back().cloned(),
    ) else {
        return Ok(vec![]);
    };
    Ok(days_between(&first, &last)?
        .into_iter()
        .map(|day| {
            days.remove(&day).unwrap_or(GlobalDay {
                day,
                ..Default::default()
            })
        })
        .collect())
}

/// Day `day`'s figures in `days`, zeros when new.
fn on<'a>(days: &'a mut BTreeMap<String, GlobalDay>, day: &str) -> &'a mut GlobalDay {
    days.entry(day.to_string()).or_insert_with(|| GlobalDay {
        day: day.into(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests;
