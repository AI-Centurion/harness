//! Finds the commands that would be better run on GitHub than on this Mac, from the record of what agents' commands
//! cost (command_runs.rs). One heavy run is enough. Harness proposes each found command once, as a queue item in a
//! project with its repository; `harness-command commands-to-move-to-github` prints them without proposing.

use std::collections::BTreeMap;
use std::path::Path;

use crate::db::{self, CommandRecords, RecordedRun};
use crate::git;

mod command_kind;
mod github_time;
mod limits;
mod report;
mod workflow_times;
use command_kind::*;
use github_time::*;
use limits::*;
pub use report::*;
pub use workflow_times::{repository_on_github, RepositoryOnGithub};

#[cfg(test)]
mod tests;

/// A kind of command in one repository that crossed a limit.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandToMove {
    pub repository: String,
    /// Its kind's name, as `cargo test`.
    pub name: &'static str,
    /// How many runs of 5 seconds or more were recorded.
    pub runs: usize,
    /// The longest run's text and seconds.
    pub longest_command: String,
    pub longest_seconds: f64,
    /// How long that run would take on GitHub; None when there is nothing to tell it from.
    pub github: Option<GithubTime>,
    /// The limits it crossed, in words.
    pub reasons: Vec<String>,
}

impl CommandToMove {
    pub fn seconds_saved(&self) -> f64 {
        self.github
            .as_ref()
            .map_or(0.0, |g| self.longest_seconds - g.seconds)
    }
}

/// Every command in `records` that crossed a limit, the one that saves the most time first. `on_github` looks a
/// repository up on GitHub; one it does not find is left out, as nothing can run there.
pub fn commands_to_move(
    records: &CommandRecords,
    on_github: &dyn Fn(&str) -> Option<RepositoryOnGithub>,
) -> Vec<CommandToMove> {
    let mut found = vec![];
    for (repository, kinds) in runs_by_kind(&records.runs) {
        let Some(github) = on_github(repository) else {
            continue;
        };
        for (kind, runs) in kinds {
            let kept_bytes = kind
                .kept_folder
                .and_then(|folder| largest_folder(records, repository, folder));
            found.extend(evaluate(repository, kind, &runs, kept_bytes, &github));
        }
    }
    found.sort_by(|a, b| b.seconds_saved().total_cmp(&a.seconds_saved()));
    found
}

/// Each repository's runs of each kind of command GitHub could run.
fn runs_by_kind(
    runs: &[RecordedRun],
) -> BTreeMap<&str, BTreeMap<&'static CommandKind, Vec<&RecordedRun>>> {
    let mut by_kind: BTreeMap<&str, BTreeMap<&'static CommandKind, Vec<&RecordedRun>>> =
        BTreeMap::new();
    for run in runs {
        if let Some(kind) = command_kind(&run.command) {
            by_kind
                .entry(&run.repository)
                .or_default()
                .entry(kind)
                .or_default()
                .push(run);
        }
    }
    by_kind
}

/// The size of the largest folder named `name` that `repository`'s working trees kept at the last nightly measurement.
fn largest_folder(records: &CommandRecords, repository: &str, name: &str) -> Option<u64> {
    let of_repository = records
        .folders
        .iter()
        .filter(|f| f.repository.as_deref() == Some(repository));
    of_repository
        .filter(|f| f.folder.ends_with(name))
        .map(|f| f.bytes)
        .max()
}

fn evaluate(
    repository: &str,
    kind: &'static CommandKind,
    runs: &[&RecordedRun],
    kept_bytes: Option<u64>,
    on_github: &RepositoryOnGithub,
) -> Option<CommandToMove> {
    let longest = runs.iter().max_by(|a, b| a.seconds.total_cmp(&b.seconds))?;
    let github = github_time(kind, longest, on_github);
    let costs = HeaviestCosts {
        written_bytes: runs.iter().filter_map(|r| r.written_bytes).max(),
        processor_seconds: runs
            .iter()
            .filter_map(|r| r.processor_seconds)
            .max_by(f64::total_cmp),
        kept_bytes,
        seconds_saved: github.as_ref().map(|g| longest.seconds - g.seconds),
    };
    let reasons = costs.limits_crossed();
    (!reasons.is_empty()).then(|| CommandToMove {
        repository: repository.to_string(),
        name: kind.name,
        runs: runs.len(),
        longest_command: longest.command.clone(),
        longest_seconds: longest.seconds,
        github,
        reasons,
    })
}

/// `harness-command commands-to-move-to-github [<days>]`: the report on the last day's commands, or the last `<days>`.
pub fn commands_to_move_cli(args: &[String]) -> Result<String, String> {
    let days = match args {
        [] => Some(1),
        [days] => days.parse().ok().filter(|d| *d >= 1),
        _ => None,
    };
    let days: u32 = days.ok_or_else(|| crate::usage("commands-to-move-to-github"))?;
    let records = db::command_records(&crate::cli::app_db()?, days)?;
    Ok(report(
        &commands_to_move(&records, &repository_on_github),
        records.runs.len(),
        days,
    ))
}

/// Proposes each of `commands` as a queue item in the first project with its repository, unless it was proposed
/// before. Returns the items' numbers.
pub fn propose(
    conn: &rusqlite::Connection,
    commands: &[CommandToMove],
) -> Result<Vec<i64>, String> {
    let mut projects: BTreeMap<String, String> = BTreeMap::new();
    for project in db::visible_projects(conn, false)? {
        for folder in &project.project_contexts {
            if let Some(repository) = git::origin_owner_name(Path::new(&folder.path)) {
                projects
                    .entry(repository)
                    .or_insert_with(|| project.id.clone());
            }
        }
    }
    let mut items = vec![];
    for command in commands {
        let Some(project) = projects.get(&command.repository) else {
            continue;
        };
        if db::claim_github_proposal(conn, &command.repository, command.name)? {
            items.push(db::add_proposed_queue_item(
                conn,
                project,
                &proposal(command),
            )?);
        }
    }
    Ok(items)
}
