//! Leaving agents the results of what they started on GitHub.

use super::*;

/// Item `item_id` started `run_ids` in one call, and each has ended.
fn finished_request(c: &rusqlite::Connection, item_id: i64, run_ids: &[i64]) {
    let request = db::GithubRequest {
        item_id,
        repository: "a/b".into(),
        branch: "fix".into(),
        commit: "0123456789".into(),
    };
    let runs: Vec<_> = run_ids
        .iter()
        .map(|&run_id| db::StartedGithubRun {
            run_id,
            command: format!("test {run_id}"),
            url: "https://run".into(),
        })
        .collect();
    db::add_github_runs(c, &request, &runs).unwrap();
    for &id in run_ids {
        db::finish_github_run(
            c,
            id,
            &db::GithubRunResult {
                conclusion: "success".into(),
                finished_at: None,
                errors: None,
                message: None,
            },
        )
        .unwrap();
    }
}

#[test]
fn an_agent_is_left_one_message_with_all_the_results_of_a_request() {
    let (c, ids) = projects_db(&["p"]);
    let talk = add_item(&c, &ids[0], "talking");
    finished_request(&c, talk, &[1, 2]);
    finished_request(&c, talk, &[3]);
    report_github_runs(&c).unwrap();
    report_github_runs(&c).unwrap();
    let messages = db::pending_messages(&c).unwrap();
    assert_eq!(messages.len(), 2, "one for each request, once");
    assert!(messages.iter().all(|m| m.item_id == talk && m.harness));
    assert!(
        messages[0].text.contains("`test 1` passed")
            && messages[0].text.contains("`test 2` passed"),
        "{}",
        messages[0].text
    );
    assert!(!db::awaits_github(&c, talk).unwrap());
}

#[test]
fn an_item_whose_agent_ended_gets_the_results_in_its_history() {
    let (c, ids) = projects_db(&["p"]);
    // A worker without a pane has ended.
    let worker = add_item(&c, &ids[0], "working");
    finished_request(&c, worker, &[1]);
    finished_request(&c, 999, &[2]);
    report_github_runs(&c).unwrap();
    assert!(db::pending_messages(&c).unwrap().is_empty());
    let history = db::queue_history(&c, worker).unwrap();
    assert!(history
        .iter()
        .any(|h| h.kind == "note" && h.text.contains("`test 1` passed")));
    assert!(
        db::github_runs_to_report(&c).unwrap().is_empty(),
        "the results of a missing item are dropped"
    );
}
