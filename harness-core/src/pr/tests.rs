use std::time::Duration;

use serde_json::{json, Value};

use super::pr_cli;
use super::report::*;

fn job(name: &str, status: &str, conclusion: &str, url: &str) -> Value {
    json!({"__typename": "CheckRun", "name": name, "status": status, "conclusion": conclusion, "detailsUrl": url})
}

fn pr(rollup: Value) -> Value {
    json!({"number": 12, "state": "OPEN", "isDraft": false, "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN",
        "baseRefName": "main", "headRefOid": "abc", "statusCheckRollup": rollup})
}

const FAILED_URL: &str = "https://github.com/o/r/actions/runs/111/job/222";

#[test]
fn the_report_gives_one_fact_per_line_then_the_failing_logs() {
    let pr = pr(json!([
        job("build", "COMPLETED", "SUCCESS", ""),
        job("test", "COMPLETED", "FAILURE", FAILED_URL)
    ]));
    let logs = [(
        "test".to_string(),
        Ok(
            "test\tRun tests\t2025-12-01T10:00:00.1234567Z \u{1b}[31mFAIL\u{1b}[0m a_test"
                .to_string(),
        ),
    )];
    let text = report(&Facts {
        branch: "feat-x",
        pr: Some(&pr),
        base: "main",
        counts: Ok("2\t3\n".into()),
        head: "abc",
        logs: &logs,
        timed_out: false,
    });
    assert_eq!(
        text,
        "branch feat-x\n#12 open\nmergeable, merge state clean\nahead 3, behind 2 of origin/main\ncheck build: passed\ncheck test: failed\n--- test failing log ---\nFAIL a_test"
    );
}

#[test]
fn a_branch_with_no_pull_request_says_so_and_still_gives_its_sync() {
    let text = report(&Facts {
        branch: "b",
        pr: None,
        base: "main",
        counts: Ok("0 1".into()),
        head: "h",
        logs: &[],
        timed_out: false,
    });
    assert_eq!(
        text,
        "branch b\nno pull request\nahead 1, behind 0 of origin/main"
    );
}

#[test]
fn the_report_says_when_head_is_not_pushed_the_wait_ran_out_or_a_log_could_not_be_read() {
    let pr = pr(json!([job("t", "IN_PROGRESS", "", "")]));
    let logs = [(
        "t".to_string(),
        Err("run 1 is still in progress".to_string()),
    )];
    let text = report(&Facts {
        branch: "b",
        pr: Some(&pr),
        base: "main",
        counts: Err("fetch failed".into()),
        head: "def",
        logs: &logs,
        timed_out: true,
    });
    for line in [
        "HEAD is not the pull request's head",
        "ahead/behind of origin/main unknown: fetch failed",
        "check t: running",
        "checks still running when the wait ended",
        "log unavailable: run 1 is still in progress",
    ] {
        assert!(text.contains(line), "{line} in {text}");
    }
}

#[test]
fn the_state_line_tells_draft_open_merged_and_closed_apart() {
    let with = |state: &str, draft: bool| {
        state_line(&json!({"number": 7, "state": state, "isDraft": draft}))
    };
    assert_eq!(
        [
            with("OPEN", true),
            with("OPEN", false),
            with("MERGED", false),
            with("CLOSED", false)
        ],
        ["#7 draft", "#7 open", "#7 merged", "#7 closed"]
    );
}

#[test]
fn the_merge_line_names_conflicts_and_an_unknown_state() {
    assert_eq!(
        merge_line(&json!({"mergeable": "CONFLICTING", "mergeStateStatus": "DIRTY"})),
        "conflicts with its base, merge state dirty"
    );
    assert_eq!(
        merge_line(&json!({"mergeable": "UNKNOWN"})),
        "mergeable unknown, merge state unknown"
    );
}

#[test]
fn sync_reads_behind_then_ahead_and_shows_output_it_cannot_read() {
    assert_eq!(
        sync_line("5\t0\n", "dev"),
        "ahead 0, behind 5 of origin/dev"
    );
    assert_eq!(
        sync_line("garbage", "main"),
        "ahead/behind of origin/main unknown: garbage"
    );
}

#[test]
fn a_pull_request_with_no_checks_says_so() {
    assert_eq!(check_lines(&[]), ["no checks"]);
    assert_eq!(
        check_lines(&[job("lint", "COMPLETED", "SKIPPED", "")]),
        ["check lint: skipped"]
    );
}

#[test]
fn waiting_goes_on_while_a_check_runs_or_an_open_pull_request_has_none_yet() {
    let running = pr(json!([job("t", "QUEUED", "", "")]));
    let done = pr(json!([job("t", "COMPLETED", "FAILURE", "")]));
    let none = pr(json!([]));
    assert!(pending(&running, Duration::from_secs(600)));
    assert!(!pending(&done, Duration::ZERO));
    assert!(pending(&none, Duration::ZERO));
    assert!(!pending(&none, CHECKS_APPEAR));
    let mut merged = none.clone();
    merged["state"] = "MERGED".into();
    assert!(!pending(&merged, Duration::ZERO));
}

#[test]
fn only_failed_actions_jobs_have_a_log_to_read() {
    let rollup = [
        job(
            "ok",
            "COMPLETED",
            "SUCCESS",
            "https://github.com/o/r/actions/runs/1/job/2",
        ),
        job("bad", "COMPLETED", "FAILURE", FAILED_URL),
        job(
            "elsewhere",
            "COMPLETED",
            "FAILURE",
            "https://ci.example.com/build/9",
        ),
        json!({"__typename": "StatusContext", "context": "vercel", "state": "FAILURE", "targetUrl": "https://vercel.com"}),
    ];
    assert_eq!(
        failed_jobs(&rollup),
        [(
            "bad".to_string(),
            ["run", "view", "--job", "222", "--log-failed"]
                .map(String::from)
                .to_vec()
        )]
    );
}

#[test]
fn a_long_log_keeps_its_last_lines_and_says_how_many_it_left_out() {
    let log: String = (1..=5)
        .map(|i| format!("j\ts\t2025-12-01T10:00:00.0000000Z line {i}\n"))
        .collect();
    assert_eq!(
        failing_lines(&log, 2),
        "(3 earlier lines left out)\nline 4\nline 5"
    );
    assert_eq!(failing_lines("plain text", 2), "plain text");
    assert_eq!(
        failing_lines("j\ts\t2025-12-01T10:00:00.0000000Z ^[[36;1mnpx tsc^[[0m", 2),
        "npx tsc"
    );
}

#[test]
fn a_whole_job_log_is_cut_to_the_failing_step_up_to_its_last_error() {
    let log = [
        "##[group]Run npm ci",
        "added 3 packages",
        "##[group]Run npx tsc",
        "x.ts(1,1): note",
        "##[error]x.ts(1,1): error TS1",
        "##[error]Process completed with exit code 1.",
        "Post job cleanup.",
    ]
    .map(|l| format!("Type-check\tUNKNOWN STEP\t2026-12-17T02:30:04.3348905Z {l}\n"))
    .concat();
    assert_eq!(failing_lines(&log, 40), "##[group]Run npx tsc\nx.ts(1,1): note\n##[error]x.ts(1,1): error TS1\n##[error]Process completed with exit code 1.");
}

#[test]
fn pr_refuses_arguments_other_than_wait() {
    assert_eq!(
        pr_cli(&["--now".to_string()]),
        Err("Usage: harness-command pr [--wait]".into())
    );
    assert_eq!(
        pr_cli(&["--wait".to_string(), "x".to_string()]),
        Err("Usage: harness-command pr [--wait]".into())
    );
}
