//! `harness-command workflow-run [<run id> | --branch <branch>] [--repository <owner/name>] [--wait]`: GitHub Actions
//! runs with each job's result and the failing log lines of each failed job, in one call, so an agent need not run
//! `gh run list`, `gh run view` and `gh run watch` by hand. Unlike `pr`, it needs no pull request, so it can follow a
//! release or deploy on the default branch after a merge.

use std::path::Path;

use chrono::Utc;
use serde_json::Value;

use crate::{git, poll_github, pr};

mod arguments;
mod report;
use arguments::{parse, Arguments, Runs};

/// The fields `gh run list` reads to find each workflow's newest run and whether it is over.
const LIST_FIELDS: &str = "databaseId,workflowDatabaseId,headSha,status,updatedAt";

/// How many of a branch's newest runs are looked through for each workflow's newest.
const RUNS_READ: &str = "100";

/// The fields `gh run view` reads: the run and its jobs.
const VIEW_FIELDS: &str = "databaseId,workflowName,displayTitle,headBranch,headSha,status,conclusion,createdAt,url,jobs";

pub fn workflow_run_cli(args: &[String]) -> Result<String, String> {
    let Arguments { runs, repository, wait } = parse(args)?;
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let github = GitHub { cwd: &cwd, repository };
    let (runs, timed_out) = match runs {
        Runs::Id(id) => {
            let (run, timed_out) = if wait { poll_github::wait_while(|| github.run(id), |run, _| !report::is_over(run))? } else { (github.run(id)?, false) };
            (vec![run], timed_out)
        }
        Runs::Branch(branch) => github.branch_runs(branch, wait)?,
        Runs::CurrentBranch => github.branch_runs(&current_branch(&cwd)?, wait)?,
    };
    let reports: Vec<String> = runs.iter().map(|run| report::report(run, &pr::failing_logs(&cwd, &report::job_checks(run), repository))).collect();
    let gave_up = timed_out.then(|| "still running when the wait ended after 30 minutes; run the command again to go on waiting".to_string());
    Ok(reports.into_iter().chain(gave_up).collect::<Vec<_>>().join("\n\n"))
}

/// The branch checked out in `cwd`.
fn current_branch(cwd: &Path) -> Result<String, String> {
    let branch = git::run("git", cwd, &["branch", "--show-current"]).map_err(|e| format!("{e} Name a run id, or a branch with --branch <branch>."))?;
    match branch.trim() {
        "" => Err("Not on a branch: HEAD is detached. Name a run id, or a branch with --branch <branch>.".into()),
        branch => Ok(branch.to_string()),
    }
}

/// A repository on GitHub, read with `gh`: `repository` (`owner/name`), or the one `cwd` is in.
struct GitHub<'a> {
    cwd: &'a Path,
    repository: Option<&'a str>,
}

impl GitHub<'_> {
    /// `gh run <args>` in the repository, as JSON.
    fn gh_run(&self, args: &[&str]) -> Result<Value, String> {
        let repo = self.repository.map_or(Vec::new(), |r| vec!["--repo", r]);
        let out = git::run("gh", self.cwd, &[&["run"], args, &repo].concat())?;
        serde_json::from_str(&out).map_err(|e| format!("Could not read what `gh run` printed: {e}"))
    }

    /// Run `id` with its jobs.
    fn run(&self, id: u64) -> Result<Value, String> {
        self.gh_run(&["view", &id.to_string(), "--json", VIEW_FIELDS])
            .map_err(|e| format!("Could not read run {id}: {e}\nCheck the run id, and name its repository with --repository <owner/name> when it is not this folder's."))
    }

    /// The newest run of each workflow on `branch`, as `gh run list` gives `LIST_FIELDS`.
    fn newest_runs(&self, branch: &str) -> Result<Vec<Value>, String> {
        let listed = self
            .gh_run(&["list", "--branch", branch, "--limit", RUNS_READ, "--json", LIST_FIELDS])
            .map_err(|e| format!("Could not list the runs on {branch}: {e}\nRun it in a folder of the repository, or name the repository with --repository <owner/name>."))?;
        Ok(report::newest_per_workflow(listed.as_array().map_or(&[], |v| v)))
    }

    /// The commit at the end of `branch`; None when GitHub has no such branch, as once it was merged and deleted.
    fn branch_head(&self, branch: &str) -> Result<Option<String>, String> {
        let path = format!("repos/{}/commits/{}", self.repository.unwrap_or("{owner}/{repo}"), git::url_path(branch));
        match git::run("gh", self.cwd, &["api", &path, "--jq", ".sha"]) {
            Ok(sha) => Ok(Some(sha.trim().to_string())),
            Err(e) if e.contains("HTTP 404") || e.contains("HTTP 422") => Ok(None),
            Err(e) => Err(format!("Could not read the newest commit of {branch}: {e}")),
        }
    }

    /// The newest run of each workflow on `branch` with its jobs, first waiting for them to end with `wait`; and
    /// whether that wait gave up.
    fn branch_runs(&self, branch: &str, wait: bool) -> Result<(Vec<Value>, bool), String> {
        let (newest, timed_out) = if wait {
            let read = || Ok((self.newest_runs(branch)?, self.branch_head(branch)?));
            let ((newest, _), timed_out) = poll_github::wait_while(read, |(runs, head), waited| report::pending(runs, head.as_deref(), waited, Utc::now()))?;
            (newest, timed_out)
        } else {
            (self.newest_runs(branch)?, false)
        };
        if newest.is_empty() {
            return Err(format!("No workflow has run on branch {branch}. Check the branch's name and that it is pushed; just after a push, add --wait to wait for its runs to start."));
        }
        let runs = newest.iter().filter_map(|r| r["databaseId"].as_u64()).map(|id| self.run(id)).collect::<Result<_, _>>()?;
        Ok((runs, timed_out))
    }
}

#[cfg(test)]
mod tests;
