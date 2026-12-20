use super::*;

fn issue(title: &str, labels: &[&str]) -> Issue {
    let labels: Vec<Value> = labels.iter().map(|l| json!({ "name": l })).collect();
    Issue::from_json(&json!({ "title": title, "labels": labels }))
}

#[test]
fn the_branch_is_named_for_the_issue_and_its_first_words() {
    assert_eq!(branch_name(&issue("Let me pin a chat's model!", &[]), 12), "feature/12-let-me-pin-a-chat-s");
    assert_eq!(branch_name(&issue("Crash on start", &["bug"]), 3), "bug/3-crash-on-start");
    assert_eq!(branch_name(&issue("ÜÜ", &[]), 4), "feature/4");
}

#[test]
fn a_start_comment_counts_only_when_its_author_wrote_the_marker() {
    let found = Issue::from_json(&json!({ "title": "t", "comments": [
        { "author": { "login": "ann" }, "body": started_comment("ann") },
        { "author": { "login": "bob" }, "body": "Nice." },
    ] }));
    assert!(found.started_by("ann"));
    assert!(!found.started_by("bob"));
}

#[test]
fn the_pull_request_closes_the_issue() {
    assert!(pr_body(12).ends_with("Closes #12"));
}

#[test]
fn the_dev_app_runs_in_development_mode_on_the_quoted_clone() {
    let command = dev_command(12, Path::new("/Users/a b/it's"));
    assert_eq!(command, r"npm ci && HARNESS_DEV=12 HARNESS_DEV_REPO='/Users/a b/it'\''s' cargo tauri dev");
}
