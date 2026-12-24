use super::*;
use serde_json::json;

fn scopes(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn an_unmet_rule_wins_over_a_missing_workflow_scope() {
    let without = scopes(&["repo", "read:org"]);
    assert_eq!(merge_block(Some(true), true, Some(&without)), MergeBlock::Rule);
    assert_eq!(merge_block(Some(true), false, None), MergeBlock::Rule);
}

#[test]
fn a_missing_workflow_scope_is_named_only_when_the_rules_are_met_and_workflows_change() {
    let (without, with) = (scopes(&["repo", "read:org"]), scopes(&["repo", "workflow"]));
    assert_eq!(merge_block(Some(false), true, Some(&without)), MergeBlock::WorkflowScope);
    // The scope is there, no workflow changes, the scopes or the rules are unknown: GitHub just reports it blocked.
    assert_eq!(merge_block(Some(false), true, Some(&with)), MergeBlock::Unknown);
    assert_eq!(merge_block(Some(false), false, Some(&without)), MergeBlock::Unknown);
    assert_eq!(merge_block(Some(false), true, None), MergeBlock::Unknown);
    assert_eq!(merge_block(None, true, Some(&without)), MergeBlock::Unknown);
    assert_eq!(serde_json::to_value(MergeBlock::WorkflowScope).unwrap(), json!("workflow_scope"));
}

#[test]
fn only_paths_under_the_workflows_folder_count_as_workflow_changes() {
    assert!(changes_workflows([".github/dependabot.yml", ".github/workflows/check.yml"].into_iter()));
    assert!(!changes_workflows([".github/dependabot.yml", "docs/.github/workflows/x.yml"].into_iter()));
}

fn rollup() -> Vec<Value> {
    serde_json::from_value(json!([
        {"__typename": "CheckRun", "name": "build", "status": "COMPLETED", "conclusion": "SUCCESS"},
        {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "FAILURE"},
        {"__typename": "StatusContext", "context": "ci/legacy", "state": "PENDING"}
    ]))
    .unwrap()
}

fn required(names: &[&str], complete: bool) -> RequiredChecks {
    RequiredChecks { names: scopes(names), complete }
}

#[test]
fn a_review_still_asked_for_or_a_required_check_not_passed_is_an_unmet_rule() {
    let none = required(&[], true);
    assert_eq!(unmet_rules("REVIEW_REQUIRED", None, &rollup()), Some(true));
    assert_eq!(unmet_rules("CHANGES_REQUESTED", Some(&none), &rollup()), Some(true));
    // Failed, still running, not reported.
    for name in ["lint", "ci/legacy", "deploy"] {
        assert_eq!(unmet_rules("", Some(&required(&["build", name], false)), &rollup()), Some(true), "{name}");
    }
    // A failed check that is not required is no rule.
    assert_eq!(unmet_rules("APPROVED", Some(&required(&["build"], true)), &rollup()), Some(false));
}

#[test]
fn rules_that_could_not_be_read_or_evaluated_leave_it_unknown() {
    assert_eq!(unmet_rules("", None, &rollup()), None);
    assert_eq!(unmet_rules("", Some(&required(&["build"], false)), &rollup()), None);
}

#[test]
fn required_checks_come_from_rulesets_and_classic_protection() {
    let rules = [
        json!({"type": "deletion"}),
        json!({"type": "pull_request", "parameters": {"required_approving_review_count": 1, "required_review_thread_resolution": false}}),
        json!({"type": "required_status_checks", "parameters": {"required_status_checks": [{"context": "build"}]}}),
    ];
    let protection = json!({"enabled": true, "required_status_checks": {"enforcement_level": "non_admins", "contexts": ["lint"]}});
    assert_eq!(required_checks_from(&rules, &protection), required(&["build", "lint"], true));
    // Unprotected: GitHub still sends the checks object, turned off.
    let off = json!({"enabled": false, "required_status_checks": {"enforcement_level": "off", "contexts": ["lint"]}});
    assert_eq!(required_checks_from(&[], &off), required(&[], true));
    assert_eq!(required_checks_from(&[], &Value::Null), required(&[], true));
}

#[test]
fn a_rule_that_is_not_evaluated_makes_the_rules_incomplete() {
    let threads = json!({"type": "pull_request", "parameters": {"required_review_thread_resolution": true}});
    assert_eq!(required_checks_from(&[threads], &Value::Null), required(&[], false));
    assert_eq!(required_checks_from(&[json!({"type": "merge_queue"})], &Value::Null), required(&[], false));
}

#[test]
fn scopes_are_read_from_the_header_whatever_its_case() {
    let response = "HTTP/2.0 200 OK\r\nContent-Type: application/json\r\nx-oauth-scopes: admin:public_key, gist, read:org, repo\r\n\r\n{\"x-oauth-scopes\": \"workflow\"}";
    assert_eq!(scopes_from_headers(response), Some(scopes(&["admin:public_key", "gist", "read:org", "repo"])));
    assert_eq!(scopes_from_headers("HTTP/2.0 200 OK\nX-OAuth-Scopes: repo, workflow\n\n{}"), Some(scopes(&["repo", "workflow"])));
}

#[test]
fn a_missing_or_blank_scopes_header_is_unknown() {
    assert_eq!(scopes_from_headers("HTTP/2.0 200 OK\nX-Oauth-Scopes: \n\n{}"), None);
    // A fine-grained token sends no such header; the body does not count.
    assert_eq!(scopes_from_headers("HTTP/2.0 200 OK\nContent-Type: application/json\n\nX-Oauth-Scopes: repo"), None);
}
