//! `harness-command pr [--wait]`: the pull request, sync with its base, and CI state of the branch checked out in the
//! current folder, in one call, so an agent need not run `git fetch`, `git merge-base`, `gh pr view` and
//! `gh run view` one turn at a time, nor poll CI in a sleep loop.

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::git;

pub mod report;

/// How often `--wait` reads the checks again, and when it gives up.
const POLL: Duration = Duration::from_secs(20);
const WAIT_LIMIT: Duration = Duration::from_secs(30 * 60);

/// The fields `gh pr view` reads: state, merge state, base, head commit and checks in one call.
const FIELDS: &str =
    "number,state,isDraft,mergeable,mergeStateStatus,baseRefName,headRefOid,statusCheckRollup";

pub fn pr_cli(args: &[String]) -> Result<String, String> {
    let wait = match args {
        [] => false,
        [w] if w == "--wait" => true,
        _ => return Err(crate::usage("pr")),
    };
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let branch = git::run("git", &cwd, &["rev-parse", "--abbrev-ref", "HEAD"])?
        .trim()
        .to_string();
    if branch == "HEAD" {
        return Err("Not on a branch: HEAD is detached.".into());
    }
    let (pr, timed_out) = if wait {
        wait_for_checks(&cwd, &branch)?
    } else {
        (view(&cwd, &branch)?, false)
    };
    let base = pr
        .as_ref()
        .and_then(|p| p["baseRefName"].as_str().map(String::from))
        .or_else(|| git::default_branch(&cwd))
        .unwrap_or_else(|| "main".into());
    let counts = behind_ahead(&cwd, &base);
    let head = git::run("git", &cwd, &["rev-parse", "HEAD"])
        .map(|h| h.trim().to_string())
        .unwrap_or_default();
    let logs = pr
        .as_ref()
        .map(|p| failing_logs(&cwd, p))
        .unwrap_or_default();
    Ok(report::report(&report::Facts {
        branch: &branch,
        pr: pr.as_ref(),
        base: &base,
        counts,
        head: &head,
        logs: &logs,
        timed_out,
    }))
}

/// Fetches `origin`, then counts the commits of `origin/<base>` HEAD lacks and those it has that the base lacks, as
/// `git rev-list --left-right --count` prints them.
fn behind_ahead(cwd: &Path, base: &str) -> Result<String, String> {
    git::run("git", cwd, &["fetch", "--quiet", "origin"])?;
    git::run(
        "git",
        cwd,
        &[
            "rev-list",
            "--left-right",
            "--count",
            &format!("origin/{base}...HEAD"),
        ],
    )
}

/// Each failed Actions job of `pr` with its failing log as `gh run view --log-failed` prints it.
fn failing_logs(cwd: &Path, pr: &Value) -> Vec<(String, Result<String, String>)> {
    report::failed_jobs(report::rollup(pr))
        .into_iter()
        .map(|(name, args)| {
            (
                name,
                git::run(
                    "gh",
                    cwd,
                    &args.iter().map(String::as_str).collect::<Vec<_>>(),
                ),
            )
        })
        .collect()
}

/// The pull request of `branch`, read every `POLL` until no check is running or `WAIT_LIMIT` has passed, with whether
/// it gave up. A failed read while waiting (GitHub briefly unreachable) is tried again; only the first one fails.
fn wait_for_checks(cwd: &Path, branch: &str) -> Result<(Option<Value>, bool), String> {
    let start = Instant::now();
    let mut pr = view(cwd, branch)?;
    while pr
        .as_ref()
        .is_some_and(|p| report::pending(p, start.elapsed()))
    {
        if start.elapsed() >= WAIT_LIMIT {
            return Ok((pr, true));
        }
        std::thread::sleep(POLL);
        if let Ok(fresh) = view(cwd, branch) {
            pr = fresh;
        }
    }
    Ok((pr, false))
}

/// `branch`'s pull request as `gh pr view` gives `FIELDS`; None when it has none.
fn view(cwd: &Path, branch: &str) -> Result<Option<Value>, String> {
    match git::run("gh", cwd, &["pr", "view", branch, "--json", FIELDS]) {
        Ok(out) => serde_json::from_str(&out)
            .map(Some)
            .map_err(|e| e.to_string()),
        Err(e) if e.contains("no pull requests found") => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests;
