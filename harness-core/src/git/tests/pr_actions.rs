//! Turning GitHub's auto-merge on (never for a draft) and off and asking whether it is on, with the fake `gh` of tests.rs.

use super::*;

/// A repository where the fake `gh` answers every call but `api -X` with the shell line `answer`.
fn gh_repo(name: &str, answer: &str) -> PathBuf {
    fake_gh_on_path();
    let dir = repo(name);
    gh_answers(&dir, answer, "true");
    dir
}

#[test]
fn auto_merge_is_on_when_github_gives_an_auto_merge_request() {
    let dir = gh_repo("auto-merge-on", r#"echo '{"autoMergeRequest":{"mergeMethod":"SQUASH"}}'"#);
    assert_eq!(auto_merge_on(&dir, 7), Ok(true));
    assert_eq!(gh_calls(&dir), ["pr view 7 --json autoMergeRequest"]);
}

#[test]
fn auto_merge_is_off_when_github_gives_none() {
    let dir = gh_repo("auto-merge-off", r#"echo '{"autoMergeRequest":null}'"#);
    assert_eq!(auto_merge_on(&dir, 7), Ok(false));
}

#[test]
fn asking_whether_auto_merge_is_on_gives_gh_s_error_or_an_unreadable_answer() {
    let refused = gh_repo("auto-merge-refused", "echo 'no pull requests found' >&2; exit 1");
    assert_eq!(auto_merge_on(&refused, 7), Err("no pull requests found".into()));
    let garbled = gh_repo("auto-merge-garbled", "echo 'not json'");
    assert!(auto_merge_on(&garbled, 7).is_err());
}

#[test]
fn auto_merge_is_turned_off_and_on_with_gh_pr_merge_but_not_on_for_a_draft() {
    let dir = gh_repo("auto-merge-toggle", r#"echo '{"isDraft":false}'"#);
    let head = "a".repeat(40);
    assert_eq!(disable_auto_merge(&dir, 7), Ok(()));
    assert_eq!(enable_auto_merge(&dir, 7, &head), Ok(()));
    assert_eq!(
        gh_calls(&dir),
        ["pr merge 7 --disable-auto".to_string(), "pr view 7 --json isDraft".to_string(), format!("pr merge 7 --squash --auto --match-head-commit {head}")]
    );
    let draft = gh_repo("auto-merge-draft", r#"echo '{"isDraft":true}'"#);
    assert_eq!(enable_auto_merge(&draft, 7, &head), Err("The pull request is a draft. Mark it ready for review first.".into()));
    assert_eq!(gh_calls(&draft), ["pr view 7 --json isDraft"]);
}

#[test]
fn turning_auto_merge_on_refuses_a_head_that_is_no_full_hash_and_explains_a_moved_branch() {
    let answer = r#"case "$2" in view) echo '{"isDraft":false}' ;; *) echo 'GraphQL: Head branch was modified' >&2; exit 1 ;; esac"#;
    let dir = gh_repo("auto-merge-moved", answer);
    for head in ["abc", &"g".repeat(40), &"a".repeat(41)] {
        assert_eq!(enable_auto_merge(&dir, 7, head), Err("Invalid head commit.".into()), "{head}");
    }
    assert!(gh_calls(&dir).is_empty());
    assert_eq!(enable_auto_merge(&dir, 7, &"b".repeat(64)), Err("The branch has new commits. Review the updated changes, then merge again.".into()));
}
