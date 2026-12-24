//! The text `harness-command workflow-run` prints and what its wait looks at, made from `gh`'s JSON, with no process
//! calls of its own.

use std::collections::HashSet;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::{json, Value};

use crate::git;
use crate::poll_github::RUNS_APPEAR;
use crate::pr::report::{log_lines, result_lines};

/// How long after a run ends its branch is still watched: a workflow started by another's end (`on: workflow_run`), as
/// a release after the checks, gets its run a few seconds later.
const NEXT_RUN_APPEARS: Duration = Duration::from_secs(30);

/// Run `run` and its jobs, one fact per line, then the failing lines of each of its failed jobs' `logs`.
pub(super) fn report(run: &Value, logs: &[(String, Result<String, String>)]) -> String {
    let text = |key: &str| run[key].as_str().unwrap_or("?");
    let mut lines = vec![
        format!("run {} {}: {}", run["databaseId"], text("workflowName"), state(run)),
        format!("commit {} on {}: {}", text("headSha").chars().take(8).collect::<String>(), text("headBranch"), text("displayTitle")),
        format!("created {}, {}", text("createdAt"), text("url")),
    ];
    lines.extend(result_lines("job", &job_checks(run)));
    lines.extend(log_lines(logs));
    lines.join("\n")
}

/// `running`, `passed`, `failed`, `cancelled` or `skipped`, with GitHub's own word for a failure of another kind, such as
/// `failed (startup failure)`.
fn state(run: &Value) -> String {
    let checks = git::runs(&[check(run)], |_| None);
    let result = checks[0]["result"].as_str().unwrap_or("?");
    match run["conclusion"].as_str().unwrap_or_default() {
        conclusion if result == "failed" && conclusion != "failure" => format!("failed ({})", conclusion.replace('_', " ")),
        _ => result.to_string(),
    }
}

/// The jobs of `run` in the form of a pull request's checks, which `pr`'s code reads.
pub(super) fn job_checks(run: &Value) -> Vec<Value> {
    run["jobs"].as_array().into_iter().flatten().map(check).collect()
}

/// A run or a job of `gh run view` as a check run of a pull request, whose states are in capitals.
fn check(v: &Value) -> Value {
    let capitals = |key: &str| v[key].as_str().unwrap_or_default().to_uppercase();
    json!({"__typename": "CheckRun", "name": v["name"], "status": capitals("status"), "conclusion": capitals("conclusion"), "detailsUrl": v["url"]})
}

/// Whether `run` has ended.
pub(super) fn is_over(run: &Value) -> bool {
    run["status"] == "completed"
}

/// The newest of `runs` for each workflow, newest first. A run started again keeps its id.
pub(super) fn newest_per_workflow(runs: &[Value]) -> Vec<Value> {
    let mut newest_first: Vec<&Value> = runs.iter().collect();
    newest_first.sort_by_key(|r| std::cmp::Reverse(r["databaseId"].as_u64()));
    let mut seen = HashSet::new();
    newest_first.into_iter().filter(|r| seen.insert(r["workflowDatabaseId"].as_u64())).cloned().collect()
}

/// Whether a wait for a branch's newest `runs` should go on at `now`, having `waited`: one is running; or none is on the
/// branch's newest commit `head` yet and GitHub may still create them; or one ended so recently that another workflow
/// may be about to start after it.
pub(super) fn pending(runs: &[Value], head: Option<&str>, waited: Duration, now: DateTime<Utc>) -> bool {
    let just_ended = |r: &Value| {
        let ended = r["updatedAt"].as_str().and_then(|t| DateTime::parse_from_rfc3339(t).ok());
        ended.is_some_and(|t| (now - t.to_utc()).num_seconds() < NEXT_RUN_APPEARS.as_secs() as i64)
    };
    let on_head = head.is_none_or(|h| runs.iter().any(|r| r["headSha"] == h));
    runs.iter().any(|r| !is_over(r) || just_ended(r)) || (!on_head && waited < RUNS_APPEAR)
}
