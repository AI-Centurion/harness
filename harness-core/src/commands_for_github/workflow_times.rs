//! What a repository's recent successful GitHub workflow runs say about the time its commands take there.

use std::collections::HashMap;

use serde::Deserialize;

use super::command_kind;
use crate::git::run;

/// How many of the newest successful workflow runs are read.
const RUNS_READ: usize = 10;
/// The cores of GitHub's standard Linux runner.
const CORES_PUBLIC: u32 = 4;
const CORES_PRIVATE: u32 = 2;

#[derive(Debug, Clone, Default)]
pub struct RepositoryOnGithub {
    pub runner_cores: u32,
    /// The time of each kind of command its workflows run on Linux, by the kind's name.
    pub step_times: HashMap<&'static str, StepTime>,
}

/// Seconds of a workflow step, and of its job outside the step: the wait for a runner, the setup and other steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepTime {
    pub seconds: f64,
    pub wait_and_setup: f64,
}

#[derive(Deserialize)]
pub(super) struct Job {
    pub labels: Vec<String>,
    pub wait: f64,
    pub seconds: f64,
    pub steps: Vec<JobStep>,
}

#[derive(Deserialize)]
pub(super) struct JobStep {
    pub name: String,
    pub seconds: f64,
}

const JOBS_FILTER: &str = r#"[.jobs[] | select(.conclusion == "success") | {
    labels, wait: ((.started_at | fromdate) - (.created_at | fromdate)), seconds: ((.completed_at | fromdate) - (.started_at | fromdate)),
    steps: [.steps[] | select(.conclusion == "success") | {name, seconds: ((.completed_at | fromdate) - (.started_at | fromdate))}]}]"#;

/// Looks up `repository` (`owner/name`) with `gh`; None when GitHub does not show it.
pub fn repository_on_github(repository: &str) -> Option<RepositoryOnGithub> {
    let api = |path: &str, filter: &str| {
        run(
            "gh",
            &std::env::temp_dir(),
            &["api", &format!("repos/{repository}{path}"), "--jq", filter],
        )
    };
    let private = api("", ".private").ok()?.trim() == "true";
    let runs = api(
        &format!("/actions/runs?status=success&per_page={RUNS_READ}"),
        ".workflow_runs[].id",
    )
    .unwrap_or_default();
    let jobs_of_runs = runs
        .lines()
        .filter_map(|id| {
            serde_json::from_str(&api(&format!("/actions/runs/{id}/jobs"), JOBS_FILTER).ok()?).ok()
        })
        .collect();
    Some(RepositoryOnGithub {
        runner_cores: if private { CORES_PRIVATE } else { CORES_PUBLIC },
        step_times: step_times(jobs_of_runs),
    })
}

/// The median time of each kind of command over the workflow runs, whose jobs are given; a run with several steps of
/// a kind counts its longest. A step is known by its command, so one the workflow gave a name of its own is missed.
pub(super) fn step_times(jobs_of_runs: Vec<Vec<Job>>) -> HashMap<&'static str, StepTime> {
    let mut times: HashMap<&'static str, Vec<StepTime>> = HashMap::new();
    for jobs in jobs_of_runs {
        let mut longest: HashMap<&'static str, StepTime> = HashMap::new();
        for job in jobs
            .iter()
            .filter(|j| j.labels.iter().any(|l| l.contains("ubuntu")))
        {
            for step in &job.steps {
                let Some(kind) = step.name.strip_prefix("Run ").and_then(command_kind) else {
                    continue;
                };
                let time = StepTime {
                    seconds: step.seconds,
                    wait_and_setup: job.wait + job.seconds - step.seconds,
                };
                let kept = longest.entry(kind.name).or_insert(time);
                if time.seconds > kept.seconds {
                    *kept = time;
                }
            }
        }
        longest
            .into_iter()
            .for_each(|(name, time)| times.entry(name).or_default().push(time));
    }
    times
        .into_iter()
        .map(|(name, times)| (name, median(times)))
        .collect()
}

/// The step time in the middle by total time.
fn median(mut times: Vec<StepTime>) -> StepTime {
    times.sort_by(|a, b| (a.seconds + a.wait_and_setup).total_cmp(&(b.seconds + b.wait_and_setup)));
    times[times.len() / 2]
}
