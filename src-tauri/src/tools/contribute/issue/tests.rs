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
fn the_setup_script_gets_the_issue_and_the_quoted_branch() {
    assert_eq!(setup_command(12, "feature/12-it's"), r"bash scripts/cloud-build.sh 12 'feature/12-it'\''s'");
}

#[test]
fn a_cloud_session_writes_the_secret_where_the_setup_script_reads_it_then_runs_the_script() {
    let task = cloud_task(12, "feature/12-x", "s3cret_-");
    assert!(task.starts_with("Set up a development copy of Harness for issue #12"));
    assert!(task.contains("printf %s 's3cret_-' | (umask 077 && mkdir -p ~/.harness-build && cat > ~/.harness-build/link)"));
    assert!(task.contains("`bash scripts/cloud-build.sh 12 'feature/12-x'`"));
}
