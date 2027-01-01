//! What a pull request's state and checks mean for its item.

use super::*;

#[test]
fn a_heads_check_runs_count_once_all_have_finished() {
    let run = |a: &str, b: Option<&str>, c: &str| json!({ "started_at": a, "completed_at": b, "conclusion": c });
    let done = [run("2026-01-01T10:01:00Z", Some("2026-01-01T10:09:00Z"), "success"), run("2026-01-01T10:00:00Z", Some("2026-01-01T10:05:00Z"), "failure")];
    assert_eq!(
        checks_run("h", &done),
        Some(json!({ "head": "h", "started": "2026-01-01T10:00:00Z", "finished": "2026-01-01T10:09:00Z", "passed": false }))
    );
    assert_eq!(checks_run("h", &[run("2026-01-01T10:00:00Z", None, "")]), None);
    assert_eq!(checks_run("h", &[]), None);
}


#[test]
fn conflict_event_is_added_only_when_the_conflict_changes() {
    use super::conflict_event;
    let conflicting = json!({"mergeable": "CONFLICTING"});
    let clean = json!({"mergeable": "MERGEABLE"});
    assert_eq!(conflict_event(&conflicting, None), Some("conflict"));
    assert_eq!(conflict_event(&conflicting, Some("conflict_cleared")), Some("conflict"));
    assert_eq!(conflict_event(&conflicting, Some("conflict")), None);
    assert_eq!(conflict_event(&clean, Some("conflict")), Some("conflict_cleared"));
    assert_eq!(conflict_event(&clean, Some("conflict_cleared")), None);
    assert_eq!(conflict_event(&clean, None), None);
    assert_eq!(conflict_event(&json!({}), Some("conflict")), Some("conflict_cleared"));
}

#[test]
fn changed_head_branch_is_a_nonempty_branch_other_than_the_items() {
    use super::changed_head_branch;
    let on = |b: Option<&str>| QueueItem { branch: b.map(Into::into), ..item(1, "p", "checks") };
    let pr = json!({"headRefName": "theirs"});
    assert_eq!(changed_head_branch(&pr, &on(Some("mine"))), Some("theirs"));
    assert_eq!(changed_head_branch(&pr, &on(None)), Some("theirs"));
    assert_eq!(changed_head_branch(&pr, &on(Some("theirs"))), None);
    assert_eq!(changed_head_branch(&json!({"headRefName": ""}), &on(Some("mine"))), None);
    assert_eq!(changed_head_branch(&json!({}), &on(Some("mine"))), None);
}

#[test]
fn a_deklonk_or_automerge_items_open_pull_request_merges_itself() {
    use super::merges_itself;
    let ready = json!({"state": "OPEN", "body": "| Function | Branches | Coverage | CRAP |\n|-|-|-|-|\n| `f` | 6 | 100% | 6.0 |"});
    let deklonk = QueueItem { kind: Some("deklonk".into()), ..item(1, "p", "checks") };
    assert!(merges_itself(&deklonk, &json!({"state": "OPEN"})));
    assert!(!merges_itself(&deklonk, &json!({"state": "MERGED"})));
    // A ticket's own pull request carries the table in Production, and waits for the user or the judge.
    assert!(!merges_itself(&item(1, "p", "checks"), &ready));
    // An item Harness added at night waits for the user even as a deklonk.
    assert!(!merges_itself(&QueueItem { no_automerge: true, ..deklonk }, &json!({"state": "OPEN"})));
    // An ordinary item merges itself once the user turned automerge on, and only while its pull request is open.
    let automerge = QueueItem { automerge: true, ..item(1, "p", "checks") };
    assert!(merges_itself(&automerge, &ready));
    assert!(!merges_itself(&automerge, &json!({"state": "MERGED"})));
}

#[test]
fn a_worker_has_finished_once_its_pane_is_closed_and_it_is_no_longer_working() {
    use super::worker_finished;
    let pane = |state: &str, pane: Option<&str>| QueueItem { worker_pane: pane.map(Into::into), ..item(1, "p", state) };
    assert!(worker_finished(&pane("review", None)));
    assert!(worker_finished(&pane("checks", None)));
    assert!(!worker_finished(&pane("checks", Some("%1"))));
    assert!(!worker_finished(&pane("working", None)));
}

#[test]
fn pr_outcome_archives_stops_reviews_waits_or_fails() {
    use super::{pr_outcome, PrOutcome::*};
    let pr = |state: &str| json!({"state": state, "headRefOid": "h2"});
    let checks = |state: &str| json!({"state": state});
    let told = |head: Option<&str>| QueueItem { checks_head: head.map(Into::into), ..item(1, "p", "checks") };
    let fresh = told(None);
    // Merged: archived; closed: stopped; whatever the checks.
    for c in ["passed", "none", "failed", "pending"] {
        assert_eq!(pr_outcome(&pr("MERGED"), &checks(c), &fresh), Archive, "{c}");
        assert_eq!(pr_outcome(&pr("CLOSED"), &checks(c), &fresh), Stop, "{c}");
    }
    // Open and passed (or no checks): in review, unless a draft or conflicting.
    for c in ["passed", "none"] {
        assert_eq!(pr_outcome(&pr("OPEN"), &checks(c), &fresh), Review);
        assert_eq!(pr_outcome(&json!({"state": "OPEN", "isDraft": true}), &checks(c), &fresh), Wait);
        assert_eq!(pr_outcome(&json!({"state": "OPEN", "mergeable": "CONFLICTING"}), &checks(c), &fresh), Wait);
    }
    // A conflict item is archived where another item would go to review; failed and running checks still count.
    let conflict = QueueItem { kind: Some("conflict".into()), checks_head: Some("h1".into()), ..item(1, "p", "checks") };
    for c in ["passed", "none"] {
        assert_eq!(pr_outcome(&pr("OPEN"), &checks(c), &conflict), Archive);
        assert_eq!(pr_outcome(&json!({"state": "OPEN", "isDraft": true}), &checks(c), &conflict), Wait);
    }
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &conflict), Failed);
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("pending"), &conflict), Wait);
    // A checks item (it fixes failed checks) is archived the same way, a draft too: it leaves the draft as it was.
    let fix = QueueItem { kind: Some("checks".into()), ..item(1, "p", "working") };
    for c in ["passed", "none"] {
        assert_eq!(pr_outcome(&pr("OPEN"), &checks(c), &fix), Archive);
        assert_eq!(pr_outcome(&json!({"state": "OPEN", "isDraft": true}), &checks(c), &fix), Archive);
    }
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &fix), Failed);
    // Open and not passed: a failure on a head not yet told fails; anything else waits.
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("pending"), &fresh), Wait);
    assert_eq!(pr_outcome(&pr("OPEN"), &json!({}), &fresh), Wait);
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &fresh), Failed);
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &told(Some("h1"))), Failed);
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &told(Some("h2"))), Wait);
    // No head in the view reads as an empty one.
    assert_eq!(pr_outcome(&json!({"state": "OPEN"}), &checks("failed"), &told(Some(""))), Wait);
    assert_eq!(pr_outcome(&json!({"state": "OPEN"}), &checks("failed"), &fresh), Failed);
}

#[test]
fn pr_checks_reads_the_rollup_on_the_head() {
    use super::pr_checks;
    let pr = |rollup: Value| json!({"headRefOid": "h", "statusCheckRollup": rollup});
    let run = |name: &str, conclusion: &str| json!({"name": name, "status": "COMPLETED", "conclusion": conclusion});
    assert_eq!(pr_checks(&pr(json!([run("a", "SUCCESS")])))["state"], "passed");
    assert_eq!(pr_checks(&pr(json!([run("a", "SUCCESS"), run("b", "FAILURE")])))["failing"], json!(["b"]));
    assert_eq!(pr_checks(&pr(json!([{"name": "a", "status": "IN_PROGRESS"}])))["state"], "pending");
    assert_eq!(pr_checks(&json!({"headRefOid": "pr-checks-new-head"}))["state"], "pending", "no checks yet on a new head");
}

#[test]
fn an_item_run_on_github_stays_in_review_until_the_user_archives_it() {
    use super::{pr_outcome, PrOutcome::*};
    let on_github = QueueItem { text: "Fix it.\nWorker location: GitHub".into(), ..item(1, "p", "checks") };
    let pr = |state: &str| json!({"state": state, "headRefOid": "h2"});
    let passed = json!({"state": "passed"});
    assert_eq!(pr_outcome(&pr("MERGED"), &passed, &on_github), KeepInReview);
    assert_eq!(pr_outcome(&pr("CLOSED"), &passed, &on_github), Stop);
    for kind in ["conflict", "checks"] {
        let fix = QueueItem { kind: Some(kind.into()), ..on_github.clone() };
        assert_eq!(pr_outcome(&pr("OPEN"), &passed, &fix), Review, "{kind}");
    }
}

#[test]
fn a_branch_is_anothers_while_an_item_is_queued_for_it_or_its_worker_is_on_it() {
    let on = |id, state: &str, branch: &str, pane: Option<&str>| QueueItem { branch: Some(branch.into()), worker_pane: pane.map(Into::into), ..item(id, "p", state) };
    let own = on(1, "checks", "fix", Some("%1"));
    let taken = |other: QueueItem| another_has_the_branch(&[own.clone(), other], &own);
    assert!(taken(on(2, "queued", "fix", None)));
    assert!(taken(on(2, "working", "fix", Some("%2"))));
    assert!(!taken(on(2, "checks", "fix", None)));
    assert!(!taken(on(2, "queued", "other", None)));
    assert!(!another_has_the_branch(std::slice::from_ref(&own), &own));
}
