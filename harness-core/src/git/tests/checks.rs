use super::*;

#[test]
fn runs_give_each_check_its_state_and_step() {
    let rollup: Vec<Value> = serde_json::from_str(
        r#"[
            {"__typename": "CheckRun", "name": "build", "status": "IN_PROGRESS", "detailsUrl": "https://github.com/o/r/actions/runs/1/job/42"},
            {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS", "detailsUrl": "https://github.com/o/r/actions/runs/1/job/43"},
            {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://github.com/o/r/actions/runs/1/job/44"},
            {"__typename": "StatusContext", "context": "ci/legacy", "state": "PENDING", "targetUrl": "https://ci.example/1"},
            {"__typename": "CheckRun", "name": "deploy", "status": "QUEUED", "detailsUrl": "https://github.com/o/r/actions/runs/1/job/45"},
            {"__typename": "CheckRun", "name": "docs", "status": "COMPLETED", "conclusion": "SKIPPED"},
            {"__typename": "CheckRun", "name": "e2e", "status": "COMPLETED", "conclusion": "CANCELLED"},
            {"__typename": "StatusContext", "context": "ci/old", "state": "ERROR"}
        ]"#,
    )
    .unwrap();
    let asked = std::cell::RefCell::new(Vec::new());
    let got = runs(&rollup, |job| {
        asked.borrow_mut().push(job.to_string());
        (job == "42").then(|| "Run tests".to_string())
    });
    let want = serde_json::json!([
        {"name": "build", "state": "running", "result": "running", "step": "Run tests", "startedAt": null, "completedAt": null},
        {"name": "lint", "state": "passed", "result": "passed", "step": "lint", "startedAt": null, "completedAt": null},
        {"name": "test", "state": "failed", "result": "failed", "step": "test", "startedAt": null, "completedAt": null},
        {"name": "ci/legacy", "state": "running", "result": "running", "step": "ci/legacy", "startedAt": null, "completedAt": null},
        {"name": "deploy", "state": "running", "result": "running", "step": "deploy", "startedAt": null, "completedAt": null},
        {"name": "docs", "state": "passed", "result": "skipped", "step": "docs", "startedAt": null, "completedAt": null},
        {"name": "e2e", "state": "failed", "result": "cancelled", "step": "e2e", "startedAt": null, "completedAt": null},
        {"name": "ci/old", "state": "failed", "result": "failed", "step": "ci/old", "startedAt": null, "completedAt": null},
    ]);
    assert_eq!(got, want);
    // Only running jobs are looked up; a finished one or a commit status costs no call.
    assert_eq!(*asked.borrow(), ["42", "45"]);
}

// `clean_up` pinned from outside: real repositories with a bare `origin`, and a fake `gh` on PATH that answers from
// `.git/gh-ref` (the branch's tip on GitHub) and `.git/gh-delete` (its deletion), shell lines each, and logs every call.
