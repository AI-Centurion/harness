//! The commands agents started on GitHub.
use super::*;

fn started(run_id: i64, command: &str) -> StartedGithubRun {
    StartedGithubRun {
        run_id,
        command: command.into(),
        url: format!("https://github.com/a/b/actions/runs/{run_id}"),
    }
}

fn request(item_id: i64) -> GithubRequest {
    GithubRequest {
        item_id,
        repository: "a/b".into(),
        branch: "fix".into(),
        commit: "abc".into(),
    }
}

fn result(conclusion: &str) -> GithubRunResult {
    GithubRunResult {
        conclusion: conclusion.into(),
        finished_at: None,
        errors: None,
        message: None,
    }
}

fn ids(runs: Vec<GithubRun>) -> Vec<i64> {
    runs.iter().map(|r| r.started.run_id).collect()
}

#[test]
fn a_request_is_reported_once_and_only_when_all_its_runs_have_results() {
    let conn = open(":memory:").unwrap();
    add_github_runs(
        &conn,
        &request(1),
        &[started(10, "cargo test"), started(11, "npm test")],
    )
    .unwrap();
    add_github_runs(&conn, &request(2), &[started(12, "cargo test")]).unwrap();
    assert_eq!(ids(unfinished_github_runs(&conn).unwrap()), [10, 11, 12]);
    finish_github_run(&conn, 10, &result("success")).unwrap();
    assert_eq!(ids(unfinished_github_runs(&conn).unwrap()), [11, 12]);
    assert!(github_runs_to_report(&conn).unwrap().is_empty());
    finish_github_run(&conn, 11, &result("failure")).unwrap();
    let to_report = github_runs_to_report(&conn).unwrap();
    assert_eq!(
        to_report
            .iter()
            .map(|r| (r.request_id, r.result.clone()))
            .collect::<Vec<_>>(),
        [(10, Some(result("success"))), (10, Some(result("failure")))]
    );
    assert!(awaits_github(&conn, 1).unwrap());
    set_github_request_reported(&conn, 10).unwrap();
    assert!(github_runs_to_report(&conn).unwrap().is_empty());
    assert!(!awaits_github(&conn, 1).unwrap());
    assert!(awaits_github(&conn, 2).unwrap());
}

#[test]
fn an_item_awaits_only_the_command_and_commit_it_started() {
    let conn = open(":memory:").unwrap();
    add_github_runs(&conn, &request(1), &[started(10, "cargo test")]).unwrap();
    let awaits =
        |item, command, commit| awaits_github_command(&conn, item, command, commit).unwrap();
    assert!(awaits(1, "cargo test", "abc"));
    assert!(!awaits(2, "cargo test", "abc"));
    assert!(!awaits(1, "npm test", "abc"));
    assert!(!awaits(1, "cargo test", "def"));
    set_github_request_reported(&conn, 10).unwrap();
    assert!(!awaits(1, "cargo test", "abc"));
}

#[test]
fn a_run_has_its_time_once_finished_and_is_overdue_after_a_day() {
    let conn = open(":memory:").unwrap();
    add_github_runs(
        &conn,
        &request(1),
        &[started(10, "cargo test"), started(11, "npm test")],
    )
    .unwrap();
    conn.execute(
        "UPDATE github_runs SET started_at = '2026-01-01T00:00:00.000Z' WHERE run_id = 10",
        [],
    )
    .unwrap();
    let runs = unfinished_github_runs(&conn).unwrap();
    assert_eq!(
        (runs[0].overdue, runs[1].overdue, runs[0].seconds),
        (true, false, None)
    );
    let finished = GithubRunResult {
        finished_at: Some("2026-01-01T00:02:35Z".into()),
        ..result("success")
    };
    finish_github_run(&conn, 10, &finished).unwrap();
    finish_github_run(&conn, 11, &result("success")).unwrap();
    assert_eq!(
        github_runs_to_report(&conn).unwrap()[0]
            .seconds
            .map(f64::round),
        Some(155.0)
    );
}
