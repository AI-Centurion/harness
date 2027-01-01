//! The GitHub issues and pull requests that involve the user, with their comments, read through the fake `gh` of
//! tests.rs, and posting a comment.

use super::*;
use crate::git::comment_threads::{comments_of, item_comments, items_involving};
use serde_json::json;
use std::collections::HashSet;

/// A repository whose fake `gh` answers every call, `api -X` ones too, with `script`, a shell `case` on gh's arguments.
fn gh_repo(name: &str, script: &str) -> PathBuf {
    fake_gh_on_path();
    let dir = repo(name);
    std::fs::write(dir.join(".git/gh-ref"), script).unwrap();
    std::fs::write(dir.join(".git/gh-delete"), script).unwrap();
    dir
}

const ISSUE_HIT: &str = r#"{"repository_url":"https://api.github.com/repos/Acme/App","number":7,"title":"Crash","html_url":"https://github.com/Acme/App/issues/7"}"#;
const PULL_HIT: &str = r#"{"repository_url":"https://api.github.com/repos/Acme/App","number":8,"title":"Fix","html_url":"https://github.com/acme/app/pull/8","pull_request":{}}"#;
const OTHER_REPOSITORY_HIT: &str = r#"{"repository_url":"https://api.github.com/repos/acme/other","number":1,"title":"No","html_url":"h"}"#;
const NO_REPOSITORY_HIT: &str = r#"{"number":2,"title":"No","html_url":"h"}"#;
const NO_NUMBER_HIT: &str = r#"{"repository_url":"https://api.github.com/repos/acme/app","title":"No","html_url":"h"}"#;

/// A fake `gh` for the searches and the comments of issue 7 and pull request 8 of `Acme/App`.
fn involved_script() -> String {
    let line = |json: &str| format!("printf '%s\\n' '{json}'");
    format!(
        "case \"$*\" in\n\
         *involves:@me*) {}; {}; {}; {} ;;\n\
         *reviewed-by:@me*) {} ;;\n\
         *review-requested:@me*) {}; {} ;;\n\
         *issues/7/comments*) {} ;;\n\
         *issues/8/comments*) {}; echo ;;\n\
         *pulls/8/reviews*) {} ;;\n\
         *pulls/8/comments*) {} ;;\n\
         *) echo \"unexpected $*\" >&2; exit 1 ;;\n\
         esac\n",
        line(ISSUE_HIT),
        line(OTHER_REPOSITORY_HIT),
        line(NO_REPOSITORY_HIT),
        line(NO_NUMBER_HIT),
        line(ISSUE_HIT),
        line(PULL_HIT),
        line(ISSUE_HIT),
        line(r#"{"id":1,"user":{"login":"ana","type":"User"},"body":"It crashes","html_url":"c1","created_at":"2026-03-01T10:00:00Z"}"#),
        line(r#"{"id":2,"user":{"login":"me","type":"User"},"body":"Fixed here","html_url":"c2","created_at":"2026-03-01T12:00:00Z"}"#),
        line(r#"{"id":3,"user":{"login":"bo","type":"User"},"body":"","state":"CHANGES_REQUESTED","html_url":"r3","submitted_at":"2026-03-01T13:00:00Z"}"#),
        line(r#"{"id":4,"user":{"login":"bo","type":"User"},"path":"src/a.rs","body":"Typo","html_url":"l4","created_at":"2026-03-01T11:00:00Z"}"#),
    )
}

fn connected() -> HashSet<String> {
    HashSet::from(["acme/app".to_string()])
}

#[test]
fn items_involving_finds_each_item_of_a_connected_repository_once_with_its_comments_oldest_first() {
    let dir = gh_repo("comment-threads-involved", &involved_script());
    let found = items_involving(&dir, &connected(), "2026-03-01T10:15:00.000Z", "me").unwrap();
    let items: Vec<_> = found.iter().map(|f| (f.source.as_str(), f.place.as_str(), f.item.as_str(), f.kind.as_str(), f.title.as_str(), f.url.as_str())).collect();
    assert_eq!(
        items,
        [
            ("github", "Acme/App", "7", "issue", "Crash", "https://github.com/Acme/App/issues/7"),
            ("github", "Acme/App", "8", "pull_request", "Fix", "https://github.com/acme/app/pull/8"),
        ]
    );
    let issue: Vec<_> = found[0].comments.iter().map(|c| (c.id.as_str(), c.author.as_str(), c.mine, c.body.as_str(), c.url.as_str(), c.created_at.as_str())).collect();
    assert_eq!(issue, [("c1", "ana", false, "It crashes", "c1", "2026-03-01T10:00:00.000Z")]);
    let pull: Vec<_> = found[1].comments.iter().map(|c| (c.id.as_str(), c.mine, c.body.as_str())).collect();
    assert_eq!(pull, [("l4", false, "`src/a.rs`:\n\nTypo"), ("c2", true, "Fixed here"), ("r3", false, "Requested changes.")]);
    let search = |q: &str| format!("api -X GET search/issues -f q={q} updated:>=2026-03-01T10:05:00Z -f per_page=100 --paginate --jq .items[]");
    assert_eq!(
        gh_calls(&dir),
        [
            search("involves:@me"),
            "api repos/Acme/App/issues/7/comments --paginate --jq .[]".to_string(),
            search("reviewed-by:@me"),
            search("review-requested:@me"),
            "api repos/Acme/App/issues/8/comments --paginate --jq .[]".to_string(),
            "api repos/Acme/App/pulls/8/reviews --paginate --jq .[]".to_string(),
            "api repos/Acme/App/pulls/8/comments --paginate --jq .[]".to_string(),
        ]
    );
}

#[test]
fn items_involving_refuses_a_last_look_that_is_not_a_time_and_passes_on_gh_errors() {
    let dir = gh_repo("comment-threads-bad-since", &involved_script());
    assert_eq!(
        items_involving(&dir, &connected(), "yesterday", "me").unwrap_err(),
        "yesterday is not a time: premature end of input"
    );
    assert!(gh_calls(&dir).is_empty());
    let dir = gh_repo("comment-threads-search-fails", "echo 'rate limited' >&2; exit 1\n");
    assert!(items_involving(&dir, &connected(), "2026-03-01T10:15:00.000Z", "me").unwrap_err().contains("rate limited"));
    let dir = gh_repo("comment-threads-comments-fail", &format!("case \"$*\" in\n*search*) printf '%s\\n' '{ISSUE_HIT}' ;;\n*) echo 'gone' >&2; exit 1 ;;\nesac\n"));
    assert!(items_involving(&dir, &connected(), "2026-03-01T10:15:00.000Z", "me").unwrap_err().contains("gone"));
}

#[test]
fn an_answer_that_is_not_json_is_an_error() {
    let dir = gh_repo("comment-threads-not-json", "echo 'not json'\n");
    assert_eq!(item_comments(&dir, "acme/app", "7", "issue", "me").unwrap_err(), "expected ident at line 1 column 2");
}

#[test]
fn involved_items_and_thread_comments_read_as_the_signed_in_user() {
    let script = format!("case \"$*\" in\n\"api user\"*) echo me ;;\n{}", involved_script().trim_start_matches("case \"$*\" in\n"));
    let dir = gh_repo("comment-threads-signed-in", &script);
    let found = involved_items(&dir, &connected(), "2026-03-01T10:15:00.000Z").unwrap();
    assert_eq!(found.iter().map(|f| f.item.as_str()).collect::<Vec<_>>(), ["7", "8"]);
    let comments = thread_comments(&dir, "acme/app", "8", "pull_request").unwrap();
    assert_eq!(comments.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["l4", "c2", "r3"]);
}

#[test]
fn post_comment_posts_under_the_signed_in_user_and_refuses_an_empty_comment() {
    let dir = gh_repo("comment-threads-post", "true\n");
    assert_eq!(post_comment(&dir, "acme/app", "7", " \n").unwrap_err(), "The comment is empty.");
    assert!(gh_calls(&dir).is_empty());
    post_comment(&dir, "acme/app", "7", "Thanks").unwrap();
    assert_eq!(gh_calls(&dir), ["api -X POST repos/acme/app/issues/7/comments -f body=Thanks"]);
    let dir = gh_repo("comment-threads-post-refused", "echo 'HTTP 403' >&2; exit 1\n");
    assert!(post_comment(&dir, "acme/app", "7", "Thanks").unwrap_err().contains("HTTP 403"));
}

#[test]
fn bots_and_reviews_with_nothing_to_read_are_left_out_and_my_comments_are_marked() {
    let raw = [
        json!({"id": 1, "user": {"login": "Ana", "type": "User"}, "body": "Looks off", "html_url": "u1", "created_at": "2026-03-01T11:00:00Z"}),
        json!({"id": 2, "user": {"login": "dependabot[bot]", "type": "Bot"}, "body": "Bump", "html_url": "u2", "created_at": "2026-03-01T11:00:00Z"}),
        json!({"id": 3, "user": {"login": "ME", "type": "User"}, "body": "", "state": "APPROVED", "html_url": "u3", "submitted_at": "2026-03-01T12:00:00Z"}),
        json!({"id": 4, "user": {"login": "ana", "type": "User"}, "body": "", "state": "COMMENTED", "html_url": "u4", "submitted_at": "2026-03-01T12:00:00Z"}),
        json!({"id": 5, "user": {"login": "ana", "type": "User"}, "body": "No time", "html_url": "u5"}),
        json!({"id": 6, "user": {"login": "ana", "type": "User"}, "path": "src/b.rs", "body": " ", "state": "APPROVED", "html_url": "u6", "created_at": "2026-03-01T12:00:00Z"}),
    ];
    let comments = comments_of("r", &raw, "me");
    let shown: Vec<_> = comments.iter().map(|c| (c.id.as_str(), c.author.as_str(), c.mine, c.body.as_str())).collect();
    assert_eq!(shown, [("r1", "Ana", false, "Looks off"), ("r3", "ME", true, "Approved."), ("r6", "ana", false, "Approved.")]);
    assert_eq!(comments[1].created_at, "2026-03-01T12:00:00.000Z");
}
