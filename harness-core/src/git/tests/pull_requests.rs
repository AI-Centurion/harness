use super::*;

#[test]
fn merged_into_open_keeps_those_into_an_open_branch() {
    let open = vec![serde_json::json!({ "headRefName": "parent", "baseRefName": "main" })];
    let merged = vec![
        serde_json::json!({ "number": 2, "headRefName": "child", "baseRefName": "parent" }),
        serde_json::json!({ "number": 3, "headRefName": "other", "baseRefName": "main" }),
        serde_json::json!({ "number": 4, "headRefName": "orphan", "baseRefName": "gone" }),
    ];
    let kept: Vec<_> = merged_into_open(&open, merged).iter().map(|p| p["number"].as_u64()).collect();
    assert_eq!(kept, [Some(2)]);
}

#[test]
fn leave_out_merged_drops_the_merged_until_github_stops_listing_them() {
    let mut merged = std::collections::HashSet::from([5, 7]);
    let list = serde_json::json!([{ "number": 5, "state": "OPEN" }, { "number": 6, "state": "OPEN" }, { "number": 7, "state": "MERGED" }]);
    let kept = leave_out_merged(&mut merged, list);
    assert_eq!(kept, serde_json::json!([{ "number": 6, "state": "OPEN" }, { "number": 7, "state": "MERGED" }]));
    // GitHub still lists 5 as open, so it stays recorded; 7 has no open entry, so it is done.
    assert_eq!(merged, std::collections::HashSet::from([5]));
    let kept = leave_out_merged(&mut merged, serde_json::json!([{ "number": 6, "state": "OPEN" }]));
    assert_eq!(kept, serde_json::json!([{ "number": 6, "state": "OPEN" }]));
    assert!(merged.is_empty());
}

#[test]
fn leave_out_merged_passes_an_answer_that_is_not_a_list() {
    let mut merged = std::collections::HashSet::from([5]);
    assert_eq!(leave_out_merged(&mut merged, Value::Null), Value::Null);
    assert_eq!(merged, std::collections::HashSet::from([5]));
}

#[test]
fn a_merge_drops_the_pull_request_from_the_cached_list() {
    let dir = repo("merged-here");
    let open = serde_json::json!([{ "number": 1, "state": "OPEN" }, { "number": 2, "state": "OPEN" }]);
    *slot(&dir, "prs").lock().unwrap() = Some((std::time::Instant::now(), Ok(open.clone())));
    assert_eq!(pull_requests_with_merged(&dir).unwrap(), open);
    note_merged(&dir, 1);
    let left = serde_json::json!([{ "number": 2, "state": "OPEN" }]);
    assert_eq!(pull_requests_with_merged(&dir).unwrap(), left);
    assert_eq!(pull_requests_within(&dir, Duration::from_secs(300)).unwrap(), left);
    // Once GitHub's answer leaves it out too, the record goes: a pull request reopened under that number shows again.
    *slot(&dir, "prs").lock().unwrap() = Some((std::time::Instant::now(), Ok(left.clone())));
    assert_eq!(pull_requests_with_merged(&dir).unwrap(), left);
    *slot(&dir, "prs").lock().unwrap() = Some((std::time::Instant::now(), Ok(open.clone())));
    assert_eq!(pull_requests_with_merged(&dir).unwrap(), open);
}

#[test]
fn sorts_open_pull_requests_after_a_merge() {
    let pr = |n: u32, base: &str, mergeable: &str, mine: bool| serde_json::json!({ "number": n, "baseRefName": base, "mergeable": mergeable, "mine": mine });
    let prs = [
        pr(1, "main", "MERGEABLE", true),
        pr(2, "main", "CONFLICTING", true),
        pr(3, "other", "MERGEABLE", true),
        pr(4, "main", "UNKNOWN", true),
        pr(5, "main", "MERGEABLE", false),
    ];
    // Opened by an agent as a bot account: not `mine`, but still updated.
    let by_agent = serde_json::json!({ "number": 6, "baseRefName": "main", "mergeable": "MERGEABLE", "mine": false, "agentProject": "p" });
    let prs = [prs.as_slice(), &[by_agent]].concat();
    let (update, conflicting, unknown) = sort_open(&prs, "main");
    let numbers = |v: Vec<&Value>| v.iter().map(|p| p["number"].as_u64().unwrap()).collect::<Vec<_>>();
    assert_eq!(numbers(update), [1, 6]);
    assert_eq!(numbers(conflicting), [2]);
    assert_eq!(numbers(unknown), [4]);
}

#[test]
fn a_review_asked_of_someone_but_me_is_awaited() {
    let me = Some("me");
    let asked = |v: serde_json::Value| awaiting_review(&v, me);
    assert!(asked(serde_json::json!([{ "login": "other" }])));
    assert!(asked(serde_json::json!([{ "login": "me" }, { "login": "other" }])));
    assert!(asked(serde_json::json!([{ "name": "team" }])));
    assert!(!asked(serde_json::json!([{ "login": "me" }])));
    assert!(!asked(serde_json::json!([])));
    assert!(!asked(serde_json::Value::Null));
    assert!(awaiting_review(&serde_json::json!([{ "login": "me" }]), None));
}

/// A fake `gh` answering the page query with `open` and the merged list with `merged` (shell, so `exit 1` fails it).
pub(super) fn lists(open: &str, merged: &str) -> String {
    format!("case \"$*\" in\n\"api user\"*) echo me ;;\n*\"api graphql\"*) {open} ;;\n*\"--state merged\"*) {merged} ;;\nesac\n")
}

pub(super) fn echo(json: &Value) -> String {
    // dash's echo would turn the `\n` of a body into a line break.
    format!("printf '%s\\n' '{json}'")
}

/// Pull request `pr`, written as `gh pr list --json` gives it, as GitHub's GraphQL API gives it.
fn graphql_node(pr: &Value) -> Value {
    let mut node = pr.clone();
    let o = node.as_object_mut().unwrap();
    let wrap = |v: Option<Value>| serde_json::json!({ "nodes": v.unwrap_or(serde_json::json!([])) });
    let author = |a: &Value| match a["login"].as_str().and_then(|l| l.strip_prefix("app/")) {
        Some(bot) => serde_json::json!({ "__typename": "Bot", "login": bot }),
        None => serde_json::json!({ "__typename": "User", "login": a["login"] }),
    };
    let rollup = wrap(o.remove("statusCheckRollup"));
    o.insert("commits".into(), serde_json::json!({ "nodes": [{ "commit": { "statusCheckRollup": { "contexts": rollup } } }] }));
    if let Some(a) = o.remove("author") {
        o.insert("author".into(), author(&a));
    }
    let requests = o.remove("reviewRequests").and_then(|r| r.as_array().cloned()).unwrap_or_default();
    o.insert("reviewRequests".into(), wrap(Some(requests.into_iter().map(|r| serde_json::json!({ "requestedReviewer": r })).collect())));
    let reviews = o.remove("latestReviews").and_then(|r| r.as_array().cloned()).unwrap_or_default();
    o.insert("latestReviews".into(), wrap(Some(reviews.iter().map(|r| serde_json::json!({ "author": author(&r["author"]) })).collect())));
    let files = o.remove("files");
    o.insert("files".into(), wrap(files));
    node
}

/// One page of the open pull requests `prs` (gh's shape), followed by the page at cursor `next` if given.
pub(super) fn page(prs: &Value, next: Option<&str>) -> Value {
    let nodes: Vec<Value> = prs.as_array().unwrap().iter().map(graphql_node).collect();
    let info = serde_json::json!({ "hasNextPage": next.is_some(), "endCursor": next });
    serde_json::json!({ "data": { "repository": { "pullRequests": { "pageInfo": info, "nodes": nodes } } } })
}

#[test]
fn fetch_pull_requests_marks_each_open_one_and_adds_those_merged_into_one() {
    let dir = super::pr_diff::gh_repo("fetch-prs", &lists(&echo(&page(&serde_json::json!([]), None)), "exit 1"));
    let me = super::viewer(&dir).unwrap();
    let passed = serde_json::json!([{"__typename": "CheckRun", "name": "ci", "status": "COMPLETED", "conclusion": "SUCCESS"}]);
    let open = serde_json::json!([
        {"number": 1, "body": "## Question for you\nWhich?", "headRefName": "one", "headRefOid": "h1", "state": "OPEN", "mergeStateStatus": "CLEAN",
         "statusCheckRollup": passed, "author": {"login": me}, "reviewRequests": [{"login": "other"}], "latestReviews": [],
         "files": [{"path": "src/App.tsx"}, {"path": "b.rs"}], "changedFiles": 2, "reviewDecision": ""},
        {"number": 2, "headRefName": "two", "headRefOid": "h2", "state": "OPEN", "statusCheckRollup": passed, "author": {"login": "app/dependabot"},
         "reviewRequests": [{"login": me}], "latestReviews": [], "files": [{"path": "b.rs"}], "changedFiles": 1},
        {"number": 3, "body": "Text", "headRefName": "three", "headRefOid": "h3", "state": "OPEN", "statusCheckRollup": passed, "author": {"login": "other"},
         "reviewRequests": [], "latestReviews": [{"author": {"login": "other"}}, {"author": {"login": me}}], "changedFiles": 0},
        {"number": 4, "body": "Text", "headRefName": "four", "headRefOid": "h4", "state": "OPEN", "statusCheckRollup": passed, "author": {"login": "other"},
         "reviewRequests": [], "latestReviews": [{"author": {"login": "other"}}], "files": [{"path": "README.md"}], "changedFiles": 1},
    ]);
    let merged = serde_json::json!([
        {"number": 5, "headRefName": "five", "baseRefName": "one", "state": "MERGED", "author": {"login": me}},
        {"number": 6, "headRefName": "six", "baseRefName": "main", "state": "MERGED", "author": {"login": me}},
        {"number": 7, "headRefName": "seven", "baseRefName": "one", "state": "MERGED", "author": {"login": "app/dependabot"}},
    ]);
    std::fs::write(dir.join(".git/gh-ref"), lists(&echo(&page(&open, None)), &echo(&merged))).unwrap();
    let prs = super::fetch_pull_requests(&dir).unwrap();
    let marks = |k: &str| prs.as_array().unwrap().iter().map(|p| (p["number"].as_u64().unwrap(), p[k].clone())).collect::<Vec<_>>();
    let all = |values: [Value; 6]| [1, 2, 3, 4, 5, 7].into_iter().zip(values).collect::<Vec<_>>();
    let (t, f) = (Value::Bool(true), Value::Bool(false));
    assert_eq!(marks("reviewer"), all([f.clone(), t.clone(), t.clone(), f.clone(), f.clone(), f.clone()]));
    assert_eq!(marks("awaitingReview"), all([t.clone(), f.clone(), f.clone(), f.clone(), f.clone(), f.clone()]));
    assert_eq!(marks("mine"), all([t.clone(), f.clone(), f.clone(), f.clone(), t.clone(), f.clone()]));
    assert_eq!(marks("dependabot"), all([f.clone(), t.clone(), f.clone(), f.clone(), f.clone(), t.clone()]));
    assert_eq!(marks("involved"), all([t.clone(), t.clone(), t.clone(), f.clone(), t.clone(), f.clone()]));
    assert_eq!(marks("openQuestion"), all([t.clone(), t.clone(), f.clone(), f.clone(), Value::Null, Value::Null]));
    assert_eq!(marks("lacksScreenshots"), all([t.clone(), f.clone(), f.clone(), f.clone(), Value::Null, Value::Null]));
    assert_eq!(marks("files"), all([serde_json::json!(["src/App.tsx", "b.rs"]), serde_json::json!(["b.rs"]), serde_json::json!([]), serde_json::json!(["README.md"]), Value::Null, Value::Null]));
    assert_eq!(prs[0]["checks"], serde_json::json!({"state": "passed", "failing": [], "running": []}));
    assert_eq!(prs[4]["checks"], serde_json::json!({"state": "none", "failing": [], "running": []}));
    assert_eq!(prs[0]["mergeBlock"], Value::Null);
    for gone in ["statusCheckRollup", "author", "reviewRequests", "latestReviews", "reviewDecision", "changedFiles", "body"] {
        assert!(prs.as_array().unwrap().iter().all(|p| p.get(gone).is_none()), "{gone}");
    }
}

#[test]
fn fetch_pull_requests_lists_one_merged_between_the_two_requests_once_as_merged() {
    let dir = super::pr_diff::gh_repo("fetch-prs-twice", &lists(&echo(&page(&serde_json::json!([]), None)), "exit 1"));
    let open = serde_json::json!([
        {"number": 1, "headRefName": "one", "headRefOid": "h1", "state": "OPEN", "author": {"login": "other"}, "reviewRequests": [], "latestReviews": []},
        {"number": 2, "headRefName": "two", "baseRefName": "one", "headRefOid": "h2", "state": "OPEN", "author": {"login": "other"}, "reviewRequests": [], "latestReviews": []},
    ]);
    let merged = serde_json::json!([{"number": 2, "headRefName": "two", "baseRefName": "one", "state": "MERGED", "author": {"login": "other"}}]);
    std::fs::write(dir.join(".git/gh-ref"), lists(&echo(&page(&open, None)), &echo(&merged))).unwrap();
    let prs = super::fetch_pull_requests(&dir).unwrap();
    let listed = prs.as_array().unwrap().iter().map(|p| (p["number"].as_u64().unwrap(), p["state"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    assert_eq!(listed, [(1, "OPEN".to_string()), (2, "MERGED".to_string())]);
}

#[test]
fn fetch_pull_requests_keeps_the_open_list_when_the_merged_one_fails() {
    let open = serde_json::json!([{"number": 1, "body": "", "headRefName": "one", "headRefOid": "h1", "state": "OPEN", "author": {"login": "other"}}]);
    let dir = super::pr_diff::gh_repo("fetch-prs-merged-fails", &lists(&echo(&page(&open, None)), "exit 1"));
    assert_eq!(super::fetch_pull_requests(&dir).unwrap().as_array().unwrap().len(), 1);
    std::fs::write(dir.join(".git/gh-ref"), lists(&echo(&page(&open, None)), "echo 'not json'")).unwrap();
    assert_eq!(super::fetch_pull_requests(&dir).unwrap().as_array().unwrap().len(), 1);
}

#[test]
fn fetch_pull_requests_asks_for_no_merged_ones_without_open_ones_and_fails_with_the_list() {
    let empty = echo(&page(&serde_json::json!([]), None));
    let dir = super::pr_diff::gh_repo("fetch-prs-none", &lists(&empty, "echo '[{\"number\": 9, \"baseRefName\": \"main\"}]'"));
    assert_eq!(super::fetch_pull_requests(&dir).unwrap(), serde_json::json!([]));
    assert!(!gh_calls(&dir).iter().any(|c| c.contains("--state merged")));
    std::fs::write(dir.join(".git/gh-ref"), lists("echo 'not json'", "exit 1")).unwrap();
    assert!(super::fetch_pull_requests(&dir).unwrap_err().starts_with("expected ident"));
    std::fs::write(dir.join(".git/gh-ref"), lists("echo 'gh: no login' >&2; exit 1", "exit 1")).unwrap();
    assert!(super::fetch_pull_requests(&dir).unwrap_err().contains("gh: no login"));
}

#[test]
fn pull_requests_answers_a_second_call_within_30_s_from_the_cache() {
    let open = serde_json::json!([{"number": 1, "body": "", "headRefName": "one", "headRefOid": "h1", "state": "OPEN", "author": {"login": "other"}}]);
    let dir = super::pr_diff::gh_repo("pull-requests-cached", &lists(&echo(&page(&open, None)), "exit 1"));
    let first = super::pull_requests(&dir).unwrap();
    assert_eq!(first.as_array().unwrap().iter().map(|p| p["number"].clone()).collect::<Vec<_>>(), [serde_json::json!(1)]);
    let calls = gh_calls(&dir).len();
    assert_eq!(super::pull_requests(&dir).unwrap(), first);
    assert_eq!(gh_calls(&dir).len(), calls);
}

#[test]
fn plain_list_error_shortens_only_the_resource_limit_error() {
    let long = "GraphQL: Resource limits for this query exceeded. (repository.pullRequests.nodes.8.number)".to_string();
    assert_eq!(plain_list_error(long), "GitHub could not load the pull requests: one of them is too large to ask for.");
    assert_eq!(plain_list_error("gh: not logged in".to_string()), "gh: not logged in");
}

