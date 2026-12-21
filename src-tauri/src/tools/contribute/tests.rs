use std::os::unix::fs::PermissionsExt;

use super::*;

/// A new empty folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-contribute-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn record(issue: u64, env: &str) -> Record {
    Record { issue, backend: "codespaces".into(), env: env.into(), fork: "me/harness-harness".into(), branch: format!("fix/{issue}"), token: None, pr: None }
}

#[test]
fn a_build_is_kept_once_per_issue_and_found_by_its_issue() {
    let c = db::open(":memory:").unwrap();
    assert_eq!(builds::find(&c, 7).unwrap(), None);
    builds::put(&c, record(7, "first")).unwrap();
    builds::put(&c, record(8, "other")).unwrap();
    builds::put(&c, record(7, "second")).unwrap();
    assert_eq!(builds::find(&c, 7).unwrap(), Some(record(7, "second")));
    assert_eq!(builds::all(&c).unwrap().len(), 2);
}

#[test]
fn only_a_closed_or_merged_pull_request_ends_a_build() {
    assert!(builds::ended("CLOSED\n"));
    assert!(builds::ended("MERGED"));
    assert!(!builds::ended("OPEN"));
    assert!(!builds::ended(""));
}

#[test]
fn the_pull_request_number_is_taken_from_the_end_of_its_url() {
    assert_eq!(pr_number("https://github.com/o/r/pull/42\n"), Some(42));
    assert_eq!(pr_number("no url"), None);
}

#[test]
fn a_pasted_token_is_kept_trimmed_and_readable_only_by_the_user() {
    let dir = scratch("keep");
    let pasted = dir.join("pasted");
    std::fs::write(&pasted, "  ghp_abc\n").unwrap();
    let kept = account::keep(&dir.join("tokens"), 9, &pasted).unwrap();
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "ghp_abc");
    assert_eq!(std::fs::metadata(&kept).unwrap().permissions().mode() & 0o777, 0o600);
    // A second build of the same issue replaces it.
    std::fs::write(&pasted, "ghp_new").unwrap();
    account::keep(&dir.join("tokens"), 9, &pasted).unwrap();
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "ghp_new");
}

#[test]
fn an_empty_paste_is_refused() {
    let dir = scratch("empty");
    let pasted = dir.join("pasted");
    std::fs::write(&pasted, "\n").unwrap();
    assert!(account::keep(&dir, 1, &pasted).is_err());
}

#[test]
fn the_answer_gives_the_link_and_says_to_keep_it_private() {
    let text = started_text(5, "the GitHub Codespace", "fix/5-x", "cs-1", "https://relay/m/r/#key=k.n");
    assert!(text.contains("https://relay/m/r/#key=k.n"));
    assert!(text.contains("share it with no one"));
    assert!(text.contains("fix/5-x"));
}

#[test]
fn only_a_fork_whose_parent_or_source_is_harness_is_taken() {
    assert!(fork::forked_from_harness(&format!("{HARNESS_REPO}\n{HARNESS_REPO}\n")));
    assert!(fork::forked_from_harness(&format!("someone/harness\n{HARNESS_REPO}\n")));
    assert!(!fork::forked_from_harness("codeallthethingz/harness-harness\ncodeallthethingz/harness-harness\n"));
    assert!(!fork::forked_from_harness("null\nnull\n"));
}

#[test]
fn a_failure_says_which_steps_already_happened() {
    let mut steps = Steps::default();
    assert_eq!(steps.failed("HTTP 404".into()), "HTTP 404");
    steps.done("forked it".into());
    steps.done("posted the start comment".into());
    let text = steps.failed("Could not start the codespace.".into());
    assert!(text.starts_with("Could not start the codespace. Already done: forked it; posted the start comment."));
    assert!(text.contains("no second comment"));
}

#[test]
fn the_start_comment_is_found_only_under_the_login_that_posted_it() {
    let comment = |login: &str| serde_json::json!({ "author": { "login": login }, "body": started_comment(login) });
    let found = Issue::from_json(&serde_json::json!({ "title": "t", "comments": [comment("me")] }));
    assert!(found.started_by("me"));
    assert!(!found.started_by("other"));
}

#[test]
fn the_pull_request_head_is_the_fork_owner() {
    assert_eq!(fork_owner("codeallthethingz/harness-harness"), "codeallthethingz");
}
