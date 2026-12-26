//! When a pull request is ready to merge.

use super::*;

#[test]
fn a_pull_request_is_ready_once_checks_pass_with_no_draft_conflict_or_queue_work_on_its_branch() {
    let on = |id, state: &str, branch: &str| QueueItem { branch: Some(branch.into()), ..item(id, "p", state) };
    let items = [
        on(1, "working", "worked"),
        on(2, "checks", "kept"),
        on(3, "review", "deklonked"),
        // The deklonk item itself, its worker gone while its own checks run: still on its branch.
        QueueItem { kind: Some("deklonk".into()), parent_id: Some(3), ..on(4, "checks", "deklonk-3") },
        on(5, "review", "reviewed"),
        on(6, "done", "finished"),
        QueueItem { project_id: "other".into(), ..on(7, "working", "elsewhere") },
        // A deklonk item for a pull request no item opened, its own pull request open: it holds the one it cleans.
        QueueItem { kind: Some("deklonk".into()), merged_prs: vec![merged(9, "orphan")], ..on(8, "review", "deklonk-9") },
    ];
    let busy = busy_branches(&items, "p");
    assert_eq!(busy, ["worked", "kept", "deklonked", "deklonk-3", "orphan"]);
    let pr = |branch: &str| json!({"headRefName": branch, "checks": {"state": "passed"}, "isDraft": false, "mergeable": "MERGEABLE"});
    let with = |branch: &str, key: &str, v: Value| {
        let mut p = pr(branch);
        p[key] = v;
        p
    };
    assert!(ready_to_merge(&pr("reviewed"), &busy));
    assert!(ready_to_merge(&pr("elsewhere"), &busy));
    assert!(ready_to_merge(&with("x", "checks", json!({"state": "none"})), &busy));
    assert!(!ready_to_merge(&with("x", "isDraft", json!(true)), &busy));
    assert!(!ready_to_merge(&with("x", "state", json!("MERGED")), &busy));
    assert!(!ready_to_merge(&with("x", "mergeable", json!("CONFLICTING")), &busy));
    assert!(!ready_to_merge(&with("x", "checks", json!({"state": "pending"})), &busy));
    assert!(!ready_to_merge(&with("x", "checks", json!({"state": "failed"})), &busy));
    assert!(!ready_to_merge(&with("x", "awaitingReview", json!(true)), &busy));
    assert!(ready_to_merge(&with("x", "awaitingReview", json!(false)), &busy));
    // Held for the user's answer to its open question.
    assert!(!ready_to_merge(&with("x", "openQuestion", json!(true)), &busy));
    assert!(ready_to_merge(&with("x", "openQuestion", json!(false)), &busy));
    // Held for its screenshots, until its description has them.
    assert!(!ready_to_merge(&with("x", "lacksScreenshots", json!(true)), &busy));
    assert!(ready_to_merge(&with("x", "lacksScreenshots", json!(false)), &busy));
    for b in ["worked", "kept", "deklonked", "deklonk-3"] {
        assert!(!ready_to_merge(&pr(b), &busy), "{b}");
    }
    let mut list = json!([pr("reviewed"), pr("worked")]);
    mark_ready(&mut list, &busy);
    assert_eq!((&list[0]["readyToMerge"], &list[1]["readyToMerge"]), (&json!(true), &json!(false)));
}
