use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::{json, Value};

use super::arguments::{parse, Arguments, Runs};
use super::report::*;
use super::{current_branch, workflow_run_cli};
use crate::poll_github::RUNS_APPEAR;

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_run_id_or_a_branch_comes_with_the_flags_in_any_order() {
    let a = strings(&["--wait", "123", "--repository", "o/r"]);
    assert_eq!(parse(&a), Ok(Arguments { runs: Runs::Id(123), repository: Some("o/r"), wait: true }));
    let a = strings(&["--repository", "o/r", "--branch", "feat/x"]);
    assert_eq!(parse(&a), Ok(Arguments { runs: Runs::Branch("feat/x"), repository: Some("o/r"), wait: false }));
    assert_eq!(parse(&[]), Ok(Arguments { runs: Runs::CurrentBranch, repository: None, wait: false }));
}

#[test]
fn wrong_arguments_say_what_to_write() {
    for a in [&["1", "2"][..], &["1", "--branch", "b"], &["--branch"], &["--branch", "--wait"], &["--repository"], &["--now"], &["--branch", "a", "--branch", "b"]] {
        assert_eq!(workflow_run_cli(&strings(a)), Err(crate::usage("workflow-run")), "{a:?}");
    }
    assert_eq!(parse(&strings(&["main"])).unwrap_err(), "main is not a run id, which is a number. For a branch's runs, use --branch main.");
    assert_eq!(parse(&strings(&["1", "--repository", "r"])).unwrap_err(), "r is not a repository: write it as owner/name.");
    assert_eq!(parse(&strings(&["--repository", "o/r"])).unwrap_err(), "With --repository, also give a run id or --branch <branch>.");
}

#[test]
fn a_detached_head_has_no_current_branch() {
    let dir = std::env::temp_dir().join(format!("harness-workflow-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| crate::git::run("git", &dir, args).unwrap();
    git(&["init", "-q", "-b", "feat"]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "x"]);
    assert_eq!(current_branch(&dir), Ok("feat".into()));
    git(&["checkout", "-q", "--detach"]);
    assert!(current_branch(&dir).unwrap_err().starts_with("Not on a branch"));
    std::fs::remove_dir_all(&dir).unwrap();
}

fn job(name: &str, status: &str, conclusion: &str, id: u32) -> Value {
    json!({"name": name, "status": status, "conclusion": conclusion, "url": format!("https://github.com/o/r/actions/runs/9/job/{id}")})
}

fn run(status: &str, conclusion: &str, jobs: Value) -> Value {
    json!({"databaseId": 9, "workflowName": "Release", "displayTitle": "feat: x", "headBranch": "main", "headSha": "0123456789abcdef",
        "status": status, "conclusion": conclusion, "createdAt": "2026-12-24T03:00:00Z", "url": "https://github.com/o/r/actions/runs/9", "jobs": jobs})
}

#[test]
fn the_report_gives_the_run_its_jobs_and_the_failing_lines() {
    let run = run("completed", "failure", json!([job("build", "completed", "success", 1), job("sign", "completed", "failure", 2), job("tag", "completed", "skipped", 3)]));
    let logs = [("sign".to_string(), Ok("sign\tRun sign\t2026-12-24T03:01:00.1234567Z ##[error]no key".to_string()))];
    assert_eq!(
        report(&run, &logs),
        "run 9 Release: failed\ncommit 01234567 on main: feat: x\ncreated 2026-12-24T03:00:00Z, https://github.com/o/r/actions/runs/9\n\
         job build: passed\njob sign: failed\njob tag: skipped\n--- sign failing log ---\n##[error]no key"
    );
    let failed = crate::pr::report::failed_jobs(&job_checks(&run));
    assert_eq!(failed, [("sign".to_string(), strings(&["run", "view", "--job", "2", "--log-failed"]))]);
}

#[test]
fn a_run_says_when_it_is_running_was_cancelled_or_could_not_start() {
    let first = |status: &str, conclusion: &str| report(&run(status, conclusion, json!([])), &[]).lines().next().unwrap().to_string();
    assert_eq!(first("in_progress", ""), "run 9 Release: running");
    assert_eq!(first("queued", ""), "run 9 Release: running");
    assert_eq!(first("completed", "cancelled"), "run 9 Release: cancelled");
    assert_eq!(first("completed", "startup_failure"), "run 9 Release: failed (startup failure)");
    assert!(report(&run("completed", "startup_failure", json!([])), &[]).ends_with("\nno jobs"));
}

fn listed(id: u64, workflow: u64, head: &str, status: &str) -> Value {
    json!({"databaseId": id, "workflowDatabaseId": workflow, "headSha": head, "status": status, "updatedAt": "2026-12-24T03:00:00Z"})
}

#[test]
fn only_the_newest_run_of_each_workflow_is_kept() {
    let runs = [listed(5, 1, "a", "completed"), listed(8, 2, "b", "completed"), listed(7, 1, "b", "completed"), listed(3, 2, "a", "completed")];
    let ids: Vec<u64> = newest_per_workflow(&runs).iter().map(|r| r["databaseId"].as_u64().unwrap()).collect();
    assert_eq!(ids, [8, 7]);
}

#[test]
fn a_branch_is_waited_for_while_a_run_is_going_is_still_to_come_or_has_just_ended() {
    let at = |time: &str| time.parse::<DateTime<Utc>>().unwrap();
    let (just_after, later) = (at("2026-12-24T03:00:10Z"), at("2026-12-24T03:05:00Z"));
    let done = [listed(1, 1, "new", "completed")];
    assert!(pending(&[listed(1, 1, "new", "in_progress")], Some("new"), Duration::from_secs(600), later));
    assert!(!pending(&done, Some("new"), Duration::ZERO, later));
    assert!(pending(&done, Some("new"), Duration::ZERO, just_after));
    assert!(pending(&done, Some("newer"), Duration::ZERO, later));
    assert!(!pending(&done, Some("newer"), RUNS_APPEAR, later));
    assert!(pending(&[], Some("new"), Duration::ZERO, later));
    assert!(!pending(&done, None, Duration::ZERO, later));
}
