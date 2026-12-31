//! What a repository's timers did on GitHub: their runs, told apart by the run's title, their open issues, which are
//! their findings, and whether GitHub still fires them. Only read, with this Mac's own `gh` login.

use std::path::Path;

use harness_core::git::{http_status, run};
use harness_core::timers::github_time_days_ago;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use super::workflow_file::{job_name, titled_timers, TIMER_WORKFLOW};
use crate::db::Timer;

/// How many of a timer's runs are listed.
const RUNS_LISTED: usize = 10;
const RUNS_PER_PAGE: usize = 100;
/// GitHub gives no more than 1,000 runs of a search.
const MOST_PAGES: usize = 10;

/// One timer's results.
#[derive(Debug, Default, PartialEq, Serialize)]
pub(crate) struct GitHubTimerResults {
    pub(crate) timer: i64,
    /// How many runs started in the last 7 days.
    pub(crate) runs_this_week: usize,
    /// Its last runs, newest first.
    pub(crate) runs: Vec<GitHubTimerRun>,
    /// Its open issues, the last changed first.
    pub(crate) findings: Vec<TimerIssue>,
    /// GitHub's name for the workflow's state, such as `active` or `disabled_inactivity`; None while there is no workflow.
    pub(crate) workflow_state: Option<String>,
    /// Why the results could not be read.
    pub(crate) error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct GitHubTimerRun {
    #[serde(skip_serializing)]
    id: u64,
    #[serde(skip_serializing)]
    title: String,
    pub(crate) url: String,
    pub(crate) started: String,
    /// GitHub's conclusion, such as `success` or `failure`; None until the run has ended.
    pub(crate) conclusion: Option<String>,
}

/// An open issue with a timer's label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct TimerIssue {
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) url: String,
    pub(crate) updated: String,
}

#[derive(Deserialize)]
struct Job {
    name: String,
    conclusion: Option<String>,
}

/// The results of `timers`, which all run in `repository`. When something cannot be read, each says why.
pub(crate) fn timer_results(home: &Path, repository: &str, timers: &[Timer]) -> Vec<GitHubTimerResults> {
    let failed = |timer: &Timer, error: String| GitHubTimerResults { timer: timer.id, error: Some(error), ..Default::default() };
    let week_ago = github_time_days_ago(7);
    let read = workflow_state(home, repository).and_then(|state| {
        let runs = if state.is_some() { recent_runs(home, repository, &week_ago)? } else { vec![] };
        Ok((state, runs))
    });
    let (workflow_state, runs) = match read {
        Ok(read) => read,
        Err(e) => return timers.iter().map(|t| failed(t, e.clone())).collect(),
    };
    let results = |timer: &Timer| {
        let findings = open_issues(home, repository, timer.id)?;
        let (runs_this_week, mut listed) = runs_of(timer.id, &runs, &week_ago);
        for run in listed.iter_mut().filter(|r| shares_a_failure(r)) {
            run.conclusion = own_conclusion(&jobs(home, repository, run.id)?, timer.id);
        }
        Ok(GitHubTimerResults { timer: timer.id, runs_this_week, runs: listed, findings, workflow_state: workflow_state.clone(), error: None })
    };
    timers.iter().map(|t| results(t).unwrap_or_else(|e| failed(t, e))).collect()
}

/// How many of `runs`, newest first, timer `id` had since `week_ago`, and its last ones.
fn runs_of(id: i64, runs: &[GitHubTimerRun], week_ago: &str) -> (usize, Vec<GitHubTimerRun>) {
    let own: Vec<&GitHubTimerRun> = runs.iter().filter(|r| titled_timers(&r.title).contains(&id)).collect();
    let this_week = own.iter().filter(|r| r.started.as_str() > week_ago).count();
    (this_week, own.into_iter().take(RUNS_LISTED).cloned().collect())
}

/// Whether `run` ended badly and has other timers' jobs too, so its conclusion may be theirs.
fn shares_a_failure(run: &GitHubTimerRun) -> bool {
    run.conclusion.as_deref().is_some_and(|c| c != "success") && titled_timers(&run.title).len() > 1
}

/// How timer `id`'s job among `jobs` ended. The job of the workflow it calls has a name that starts with its own.
fn own_conclusion(jobs: &[Job], id: i64) -> Option<String> {
    let name = job_name(id);
    jobs.iter().find(|j| j.name == name || j.name.starts_with(&format!("{name} / "))).and_then(|j| j.conclusion.clone())
}

/// `gh api`'s answer for `path` of `repository`, shaped by the jq filter `shape`.
fn read<T: DeserializeOwned>(home: &Path, repository: &str, path: &str, shape: &str) -> Result<T, String> {
    let answer = run("gh", home, &["api", &format!("repos/{repository}/{path}"), "--jq", shape])?;
    serde_json::from_str(&answer).map_err(|e| format!("GitHub's answer could not be read: {e}"))
}

fn workflow_state(home: &Path, repository: &str) -> Result<Option<String>, String> {
    match read(home, repository, &format!("actions/workflows/{TIMER_WORKFLOW}"), "{state}") {
        Ok(WorkflowState { state }) => Ok(Some(state)),
        Err(e) if http_status(&e) == Some(404) => Ok(None),
        Err(e) => Err(e),
    }
}

#[derive(Deserialize)]
struct WorkflowState {
    state: String,
}

/// The workflow's last scheduled runs, newest first: at least those since `week_ago`, as far as GitHub gives them.
pub(super) fn recent_runs(home: &Path, repository: &str, week_ago: &str) -> Result<Vec<GitHubTimerRun>, String> {
    let mut runs: Vec<GitHubTimerRun> = vec![];
    for page in 1..=MOST_PAGES {
        let path = format!("actions/workflows/{TIMER_WORKFLOW}/runs?event=schedule&per_page={RUNS_PER_PAGE}&page={page}");
        let shape = "[.workflow_runs[] | {id, title: .display_title, url: .html_url, started: .created_at, conclusion}]";
        let next: Vec<GitHubTimerRun> = read(home, repository, &path, shape)?;
        let last_page = next.len() < RUNS_PER_PAGE || next.last().is_none_or(|r| r.started.as_str() < week_ago);
        runs.extend(next);
        if last_page {
            break;
        }
    }
    Ok(runs)
}

fn open_issues(home: &Path, repository: &str, timer: i64) -> Result<Vec<TimerIssue>, String> {
    // The label github-runner/timer-issues.js gives them.
    let path = format!("issues?state=open&labels=harness-timer-{timer}&sort=updated&per_page=100");
    read(home, repository, &path, "[.[] | select(.pull_request | not) | {number, title, url: .html_url, updated: .updated_at}]")
}

fn jobs(home: &Path, repository: &str, run: u64) -> Result<Vec<Job>, String> {
    read(home, repository, &format!("actions/runs/{run}/jobs?per_page=100"), "[.jobs[] | {name, conclusion}]")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: u64, title: &str, day: u32, conclusion: Option<&str>) -> GitHubTimerRun {
        GitHubTimerRun { id, title: title.into(), url: String::new(), started: format!("2026-12-{day:02}T12:00:00Z"), conclusion: conclusion.map(String::from) }
    }

    const WEEK_AGO: &str = "2026-12-03T12:00:00Z";

    #[test]
    fn a_timer_has_the_runs_whose_title_names_it_and_counts_a_week_of_them() {
        let runs = [run(4, "Timers 1, 2", 10, None), run(3, "Timer 11", 9, Some("success")), run(2, "Timer 1", 8, Some("success")), run(1, "Timer 1", 3, Some("failure"))];
        let (this_week, listed) = runs_of(1, &runs, WEEK_AGO);
        assert_eq!((this_week, listed.iter().map(|r| r.id).collect::<Vec<_>>()), (2, vec![4, 2, 1]), "one from just a week ago is listed, not counted");
        let many: Vec<GitHubTimerRun> = (0..24).map(|id| run(id, "Timer 1", 10, Some("success"))).collect();
        let (this_week, listed) = runs_of(1, &many, WEEK_AGO);
        assert_eq!((this_week, listed.len()), (24, RUNS_LISTED));
    }

    #[test]
    fn a_failure_shared_with_other_timers_is_looked_up_by_job() {
        assert!(shares_a_failure(&run(1, "Timers 1, 11", 0, Some("failure"))));
        assert!(!shares_a_failure(&run(1, "Timer 1", 0, Some("failure"))));
        assert!(!shares_a_failure(&run(1, "Timers 1, 11", 0, Some("success"))));
        let job = |name: &str, conclusion: &str| Job { name: name.into(), conclusion: Some(conclusion.into()) };
        let jobs = [job("Timer 11 / Claude", "failure"), job("Timer 1 / Claude", "success"), job("Timer 3", "skipped")];
        let ended = |id| own_conclusion(&jobs, id);
        assert_eq!([ended(1), ended(11), ended(3), ended(4)], [Some("success".into()), Some("failure".into()), Some("skipped".into()), None]);
    }
}
