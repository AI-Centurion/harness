//! Finds the commands that would be better run on GitHub than on this Mac, from the record of what agents' commands
//! cost (command_runs.rs). One heavy run is enough. Harness proposes each found command once, in a queue item for its
//! repository; `harness-command commands-to-move-to-github` prints them without proposing.

use std::collections::BTreeMap;

use crate::db::{self, CommandRecords, RecordedRun};

mod command_kind;
mod github_time;
mod limits;
mod proposal;
mod report;
mod workflow_times;
use command_kind::*;
use github_time::*;
use limits::*;
pub use proposal::propose;
pub use report::report;
pub use workflow_times::{repository_on_github, RepositoryOnGithub};

#[cfg(test)]
mod tests;

/// A kind of command in one repository that crossed a limit.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandToMove {
    pub repository: String,
    /// Its kind's name, as `cargo test`.
    pub name: &'static str,
    /// How many runs of 5 seconds or more were recorded, and the seconds of the one in the middle by length.
    pub runs: usize,
    pub median_seconds: f64,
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

/// What the evaluation found, over every repository with recorded commands GitHub could run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Evaluation {
    pub commands: Vec<CommandToMove>,
    /// The repositories GitHub did not show, whose commands were not judged.
    pub not_on_github: Vec<String>,
}

/// Every command in `records` that crossed a limit, the one that saves the most time first. `on_github` looks a
/// repository up on GitHub.
pub fn commands_to_move(
    records: &CommandRecords,
    on_github: &dyn Fn(&str) -> Option<RepositoryOnGithub>,
) -> Evaluation {
    let mut found = Evaluation::default();
    for (repository, kinds) in runs_by_kind(&records.runs) {
        let Some(github) = on_github(repository) else {
            found.not_on_github.push(repository.to_string());
            continue;
        };
        for (kind, runs) in kinds {
            let kept_bytes = kind
                .kept_folder
                .and_then(|folder| largest_folder(records, repository, folder));
            found
                .commands
                .extend(evaluate(repository, kind, &runs, kept_bytes, &github));
        }
    }
    found
        .commands
        .sort_by(|a, b| b.seconds_saved().total_cmp(&a.seconds_saved()));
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
    let mut runs = runs.to_vec();
    runs.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    let longest = runs.last()?;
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
        median_seconds: runs[runs.len() / 2].seconds,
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
