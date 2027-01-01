use super::pull_requests::echo;
use super::*;

fn connection(nodes: Value, next: Option<&str>) -> Value {
    serde_json::json!({ "pageInfo": { "hasNextPage": next.is_some(), "endCursor": next }, "nodes": nodes })
}

fn answer(pr: Value) -> Value {
    serde_json::json!({ "data": { "repository": { "pullRequest": pr } } })
}

fn note(id: &str, login: &str, typename: &str, extra: Value) -> Value {
    let mut node = serde_json::json!({ "id": id, "body": format!("text {id}"), "url": format!("u/{id}"), "isMinimized": false, "author": { "__typename": typename, "login": login } });
    node.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    node
}

#[test]
fn reads_threads_reviews_and_comments_then_asks_only_for_the_kind_with_another_page() {
    let thread = serde_json::json!({ "id": "T1", "isResolved": false, "path": "src/a.rs", "line": null, "originalLine": 7,
        "comments": { "nodes": [note("C1", "ada", "User", serde_json::json!({ "state": "SUBMITTED" }))] } });
    let first = answer(serde_json::json!({
        "reviewThreads": connection(serde_json::json!([thread]), None),
        "reviews": connection(serde_json::json!([note("R1", "copilot", "Bot", serde_json::json!({ "state": "PENDING" }))]), Some("c1")),
        "comments": connection(serde_json::json!([note("I1", "ada", "User", serde_json::json!({ "isMinimized": true }))]), None),
    }));
    let second = answer(serde_json::json!({ "reviews": connection(serde_json::json!([note("R2", "ada", "User", serde_json::json!({ "state": "APPROVED" }))]), None) }));
    let script = format!("case \"$*\" in *reviewsAfter=c1*) {} ;; *) {} ;; esac", echo(&second), echo(&first));
    let dir = super::pr_diff::gh_repo("pr-comments-pages", &script);
    let found = pull_request_comments(&dir, 5).unwrap();
    assert_eq!(found.review_threads.len(), 1);
    let t = &found.review_threads[0];
    assert_eq!((t.id.as_str(), t.resolved, t.path.as_str(), t.line), ("T1", false, "src/a.rs", Some(7)));
    assert_eq!(t.comments[0], PrComment { id: "C1".into(), author: "ada".into(), body: "text C1".into(), url: "u/C1".into(), ..Default::default() });
    let reviews: Vec<(&str, bool, bool, bool)> = found.reviews.iter().map(|r| (r.id.as_str(), r.author_is_bot, r.pending, r.approves)).collect();
    assert_eq!(reviews, [("R1", true, true, false), ("R2", false, false, true)]);
    assert!(found.conversation[0].hidden);
    // The query's own lines follow each call's first line in the log.
    let calls: Vec<String> = gh_calls(&dir).into_iter().filter(|c| c.starts_with("api graphql")).collect();
    assert_eq!(calls.len(), 2);
    assert!(calls[0].contains("reviewThreads=true") && calls[0].contains("reviews=true") && calls[0].contains("comments=true"));
    assert!(calls[1].contains("reviewThreads=false") && calls[1].contains("reviews=true") && calls[1].contains("comments=false"));
}

#[test]
fn a_missing_pull_request_is_an_error() {
    let dir = super::pr_diff::gh_repo("pr-comments-missing", &echo(&answer(Value::Null)));
    assert_eq!(pull_request_comments(&dir, 5).unwrap_err(), "GitHub has no pull request #5 here.");
}

/// The permission lookups the fake `gh` in `dir` was asked.
fn lookups(dir: &Path) -> usize {
    gh_calls(dir).iter().filter(|c| c.contains("/permission")).count()
}

#[test]
fn write_maintain_and_admin_may_write_and_each_answer_is_kept() {
    for (permission, writes) in [("write", true), ("maintain", true), ("admin", true), ("read", false), ("none", false)] {
        let dir = super::pr_diff::gh_repo(&format!("can-write-{permission}"), &format!("echo {permission}"));
        assert_eq!(can_write(&dir, "ada-2"), Ok(writes), "{permission}");
        assert_eq!(can_write(&dir, "ada-2"), Ok(writes), "{permission}");
        assert_eq!(lookups(&dir), 1, "{permission}");
        assert_eq!(gh_calls(&dir)[0], "api repos/{owner}/{repo}/collaborators/ada-2/permission --jq .permission");
    }
}

#[test]
fn a_login_github_cannot_have_is_never_looked_up() {
    let dir = super::pr_diff::gh_repo("can-write-odd", "echo admin");
    assert_eq!(can_write(&dir, ""), Ok(false));
    assert_eq!(can_write(&dir, "ada/../x"), Ok(false));
    assert_eq!(can_write(&dir, "ada_b"), Ok(false));
    assert_eq!(lookups(&dir), 0);
}

#[test]
fn an_unknown_user_cannot_write_and_a_failed_lookup_is_asked_again() {
    let dir = super::pr_diff::gh_repo("can-write-gone", "echo 'gh: Not Found (HTTP 404)' >&2; exit 1");
    assert_eq!(can_write(&dir, "gone"), Ok(false));
    assert_eq!(can_write(&dir, "gone"), Ok(false));
    assert_eq!(lookups(&dir), 1);
    let dir = super::pr_diff::gh_repo("can-write-down", "echo 'gh: GitHub is down' >&2; exit 1");
    let error = can_write(&dir, "ada").unwrap_err();
    assert!(error.starts_with("Could not ask GitHub whether ada may write to the repository: "), "{error}");
    assert!(error.contains("GitHub is down"), "{error}");
    assert!(can_write(&dir, "ada").is_err());
    assert_eq!(lookups(&dir), 2);
}

#[test]
fn an_answer_is_trusted_for_under_ten_minutes() {
    assert!(still_trusted(Duration::from_secs(599)));
    assert!(!still_trusted(Duration::from_secs(600)));
}
