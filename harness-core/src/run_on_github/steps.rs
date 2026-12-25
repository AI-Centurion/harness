//! The jobs and steps of a run on GitHub, and the log of each finished step, for the list of runs on an item's page.
//! GitHub gives a step's log only once the step has ended, also while its job goes on.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::db::GithubRun;
use crate::git;
use crate::pr::report::{last_lines, without_timestamp};

/// The most lines of a step's log that are shown.
const MAX_LINES: usize = 2000;

/// A job of a run, as GitHub's API gives it.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct RunJob {
    id: i64,
    name: String,
    /// `completed` once it ended; else `queued`, `in_progress` or another word of GitHub's.
    status: String,
    conclusion: Option<String>,
    /// None yet while the job waits for a runner.
    #[serde(default)]
    steps: Vec<JobStep>,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
struct JobStep {
    number: i64,
    name: String,
    status: String,
    conclusion: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
}

#[derive(Deserialize)]
struct JobsAnswer {
    jobs: Vec<RunJob>,
}

/// The jobs of `run`, read from GitHub in `folder`.
pub fn read_jobs(folder: &Path, run: &GithubRun) -> Result<Vec<RunJob>, String> {
    read_jobs_with(run, &|args| git::run("gh", folder, args))
}

/// `read_jobs`, running `gh` with the arguments `gh` is given.
fn read_jobs_with(run: &GithubRun, gh: &dyn Fn(&[&str]) -> Result<String, String>) -> Result<Vec<RunJob>, String> {
    let answer = gh(&["api", &format!("repos/{}/actions/runs/{}/jobs?per_page=100", run.repository, run.started.run_id)])?;
    serde_json::from_str::<JobsAnswer>(&answer).map(|a| a.jobs).map_err(|e| e.to_string())
}

/// The log of step `step` of job `job_id` of `run`, read from GitHub in `folder`; None until GitHub has it, some
/// seconds after the step ended.
pub fn read_step_log(folder: &Path, run: &GithubRun, job_id: i64, step: i64) -> Result<Option<String>, String> {
    read_step_log_with(run, job_id, step, &|args| git::run("gh", folder, args))
}

/// `read_step_log`, running `gh` with the arguments `gh` is given.
fn read_step_log_with(run: &GithubRun, job_id: i64, step: i64, gh: &dyn Fn(&[&str]) -> Result<String, String>) -> Result<Option<String>, String> {
    // A guest may read this run only, so the job must be one of its own.
    if !read_jobs_with(run, gh)?.iter().any(|job| job.id == job_id) {
        return Err("This run has no such job.".into());
    }
    let path = format!("repos/{}/actions/jobs/{job_id}/steps/{step}/logs", run.repository);
    // Without the flag, gh refuses to print a log with colour codes.
    match gh(&["api", "--allow-escape-sequences", &path]) {
        Ok(log) => Ok(Some(shown_log(&log))),
        Err(e) if git::http_status(&e) == Some(404) => Ok(None),
        Err(e) => Err(e),
    }
}

/// `log` without the mark that starts the file, timestamps and colour codes, cut to its last lines.
fn shown_log(log: &str) -> String {
    let lines: Vec<String> = log.trim_start_matches('\u{feff}').lines().map(without_timestamp).collect();
    last_lines(&lines, MAX_LINES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::StartedGithubRun;

    const JOBS: &str = r#"{"total_count":2,"jobs":[
        {"id":5,"name":"rust","status":"in_progress","conclusion":null,"steps":[
            {"number":1,"name":"Set up job","status":"completed","conclusion":"success","started_at":"2026-12-22T05:00:00Z","completed_at":"2026-12-22T05:00:02Z"}]},
        {"id":6,"name":"ui","status":"queued","conclusion":null}]}"#;

    fn run() -> GithubRun {
        GithubRun {
            started: StartedGithubRun { run_id: 7, command: "cargo test".into(), url: "https://github.com/a/b/actions/runs/7".into() },
            request_id: 7,
            item_id: 1,
            repository: "a/b".into(),
            branch: "fix".into(),
            commit: "0123456789abcdef".into(),
            started_at: "2026-12-22T04:57:25.000Z".into(),
            overdue: false,
            result: None,
            seconds: None,
        }
    }

    /// The log of step 1 of job `job_id`, when GitHub answers `log` for job 5's.
    fn step_log(job_id: i64, log: Result<&str, &str>) -> Result<Option<String>, String> {
        let gh = |args: &[&str]| match args {
            ["api", "repos/a/b/actions/runs/7/jobs?per_page=100"] => Ok(JOBS.to_string()),
            ["api", "--allow-escape-sequences", "repos/a/b/actions/jobs/5/steps/1/logs"] => log.map(String::from).map_err(String::from),
            other => panic!("{other:?}"),
        };
        read_step_log_with(&run(), job_id, 1, &gh)
    }

    #[test]
    fn a_runs_jobs_have_their_steps_and_a_waiting_job_has_none() {
        let jobs = read_jobs_with(&run(), &|_| Ok(JOBS.into())).unwrap();
        assert_eq!(jobs.iter().map(|j| (j.id, j.name.as_str(), j.steps.len())).collect::<Vec<_>>(), [(5, "rust", 1), (6, "ui", 0)]);
        assert_eq!(jobs[0].steps[0].completed_at.as_deref(), Some("2026-12-22T05:00:02Z"));
        assert_eq!(read_jobs_with(&run(), &|_| Err("offline".into())), Err("offline".into()));
        assert!(read_jobs_with(&run(), &|_| Ok("not JSON".into())).is_err());
    }

    #[test]
    fn a_steps_log_has_no_timestamps_or_colours_and_keeps_its_tabs() {
        let log = "\u{feff}2026-12-22T05:00:00.0000000Z \u{1b}[32mok\u{1b}[0m a\tb\tc\n2026-12-22T05:00:01.0000000Z done\n";
        assert_eq!(step_log(5, Ok(log)), Ok(Some("ok a\tb\tc\ndone".into())));
    }

    #[test]
    fn a_long_log_is_cut_to_its_last_lines() {
        let log = (0..=MAX_LINES).map(|n| format!("line {n}\n")).collect::<String>();
        let shown = step_log(5, Ok(&log)).unwrap().unwrap();
        assert!(shown.starts_with("(1 earlier lines left out)\nline 1\n") && shown.ends_with(&format!("line {MAX_LINES}")));
    }

    #[test]
    fn a_log_github_does_not_have_yet_is_none_and_other_errors_are_given() {
        assert_eq!(step_log(5, Err("gh: Not Found (HTTP 404)")), Ok(None));
        assert_eq!(step_log(5, Err("offline")), Err("offline".into()));
    }

    #[test]
    fn the_log_of_another_runs_job_is_refused() {
        assert_eq!(step_log(99, Ok("secret")), Err("This run has no such job.".into()));
    }
}
