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
