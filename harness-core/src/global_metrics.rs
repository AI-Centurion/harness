//! Work by day across projects, for the global metrics pane: pull requests merged and the lines they changed (from
//! GitHub), queue items finished, and the average size of a prompt the proxy relayed. Days are UTC, as the project
//! metrics' are.

use std::collections::{BTreeMap, HashSet};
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

/// Every day from the first with any figure to the last, and the folders GitHub could not be asked about, each with why.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct GlobalMetrics {
    pub days: Vec<GlobalDay>,
    pub unread: Vec<String>,
}

/// What the database holds for the figures: the folders whose pull requests count, finished items by day, and prompt
/// sizes by day, which belong to no project and so are the same for every filter.
pub struct Recorded {
    pub folders: Vec<String>,
    pub tickets: Vec<(String, i64)>,
    pub prompts: Vec<db::PromptSizeDay>,
}

/// The figures recorded for project `project`, or for every project, archived ones too.
pub fn recorded(c: &Connection, project: Option<&str>) -> Result<Recorded, String> {
    let projects = db::list_projects(c, true)?.into_iter().filter(|p| project.is_none_or(|id| p.id == id));
    let mut folders: Vec<String> = projects.flat_map(|p| p.project_contexts.into_iter().map(|f| f.path)).collect();
    folders.sort();
    folders.dedup();
    Ok(Recorded { folders, tickets: db::finished_per_day(c, project)?, prompts: db::prompt_sizes_per_day(c)? })
}

/// The pull requests merged into the repositories of `folders`, each once however many folders share its repository,
/// asking every folder at once through `merged`; and the folders that failed, except those with no GitHub repository.
pub fn merged_in(folders: &[String], merged: impl Fn(&Path) -> Result<Vec<git::MergedChange>, String> + Sync) -> (Vec<git::MergedChange>, Vec<String>) {
    let answers: Vec<_> = std::thread::scope(|s| {
        let asks: Vec<_> = folders.iter().map(|f| s.spawn(|| merged(Path::new(f)))).collect();
        asks.into_iter().map(|a| a.join().unwrap_or_else(|_| Err("Failed.".into()))).collect()
    });
    let (mut changes, mut unread, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
    for (folder, answer) in folders.iter().zip(answers) {
        match answer {
            Ok(found) => changes.extend(found.into_iter().filter(|c| seen.insert(c.url.clone()))),
            Err(e) if git::has_no_github_repository(&e) => {}
            Err(e) => unread.push(format!("{folder}: {e}")),
        }
    }
    (changes, unread)
}

/// The figures by day, every day from the first to the last given by `days_between` (`db::days_between`).
pub fn by_day(r: &Recorded, merged: &[git::MergedChange], days_between: impl FnOnce(&str, &str) -> Result<Vec<String>, String>) -> Result<Vec<GlobalDay>, String> {
    let mut days: BTreeMap<String, GlobalDay> = BTreeMap::new();
    for m in merged {
        let d = on(&mut days, &m.day);
        d.prs += 1;
        d.lines += m.lines;
    }
    for (day, n) in &r.tickets {
        on(&mut days, day).tickets = *n;
    }
    for p in &r.prompts {
        let d = on(&mut days, &p.day);
        (d.prompts, d.avg_prompt_bytes, d.avg_trimmed_prompt_bytes) = (p.count, p.avg_in, p.avg_out);
    }
    let (Some(first), Some(last)) = (days.keys().next().cloned(), days.keys().next_back().cloned()) else { return Ok(vec![]) };
    Ok(days_between(&first, &last)?.into_iter().map(|day| days.remove(&day).unwrap_or(GlobalDay { day, ..Default::default() })).collect())
}

/// Day `day`'s figures in `days`, zeros when new.
fn on<'a>(days: &'a mut BTreeMap<String, GlobalDay>, day: &str) -> &'a mut GlobalDay {
    days.entry(day.to_string()).or_insert_with(|| GlobalDay { day: day.into(), ..Default::default() })
}

#[cfg(test)]
mod tests;
