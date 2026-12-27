use super::pull_requests::{echo, lists, page};
use super::*;

/// A fake `gh` whose page query answers `first` without a cursor and `second` at cursor c1.
fn two_pages(first: &str, second: &str) -> String {
    lists(&format!("case \"$*\" in *after=c1*) {second} ;; *) {first} ;; esac"), "exit 1")
}

/// The page sizes the page queries asked for, in order.
fn page_sizes(dir: &Path) -> Vec<String> {
    gh_calls(dir).iter().filter_map(|c| c.strip_prefix("api graphql")).filter_map(|c| c.split("first=").nth(1)?.split(' ').next().map(String::from)).collect()
}

fn numbers(prs: &Value) -> Vec<u64> {
    prs.as_array().unwrap().iter().filter_map(|p| p["number"].as_u64()).collect()
}

fn pr(n: u32) -> Value {
    serde_json::json!({ "number": n, "headRefName": format!("b{n}"), "headRefOid": format!("h{n}"), "state": "OPEN", "author": { "login": "other" } })
}

#[test]
fn follows_the_pages_to_the_end_and_drops_a_pull_request_listed_twice() {
    let first = echo(&page(&serde_json::json!([pr(1), pr(2)]), Some("c1")));
    let second = echo(&page(&serde_json::json!([pr(2), pr(3)]), None));
    let dir = super::pr_diff::gh_repo("pages-follow", &two_pages(&first, &second));
    assert_eq!(numbers(&super::fetch_pull_requests(&dir).unwrap()), [1, 2, 3]);
    assert_eq!(page_sizes(&dir), ["25", "25"]);
}

#[test]
fn asks_a_refused_page_again_smaller_then_goes_back_to_full_pages() {
    let refused = "echo 'gh: Resource limits for this query exceeded.' >&2; exit 1";
    let first = format!("case \"$*\" in *first=25*) {refused} ;; *) {} ;; esac", echo(&page(&serde_json::json!([pr(1)]), Some("c1"))));
    let dir = super::pr_diff::gh_repo("pages-smaller", &two_pages(&first, &echo(&page(&serde_json::json!([pr(2)]), None))));
    assert_eq!(numbers(&super::fetch_pull_requests(&dir).unwrap()), [1, 2]);
    assert_eq!(page_sizes(&dir), ["25", "12", "25"]);
}

#[test]
fn fails_the_whole_list_when_one_pull_request_is_refused_or_a_later_page_fails() {
    let refused = "echo 'gh: Resource limits for this query exceeded.' >&2; exit 1";
    let dir = super::pr_diff::gh_repo("pages-refused", &lists(refused, "exit 1"));
    assert_eq!(super::fetch_pull_requests(&dir).unwrap_err(), "GitHub could not load the pull requests: one of them is too large to ask for.");
    assert_eq!(page_sizes(&dir), ["25", "12", "6", "3", "1"]);
    let first = echo(&page(&serde_json::json!([pr(1)]), Some("c1")));
    std::fs::write(dir.join(".git/gh-ref"), two_pages(&first, "echo 'gh: GitHub is down' >&2; exit 1")).unwrap();
    assert_eq!(super::fetch_pull_requests(&dir).unwrap_err(), "gh: GitHub is down");
}

#[test]
fn reads_the_checks_past_a_pull_requests_first_hundred() {
    let passed = serde_json::json!({ "__typename": "CheckRun", "name": "ci", "status": "COMPLETED", "conclusion": "SUCCESS" });
    let failed = serde_json::json!({ "__typename": "StatusContext", "context": "deploy", "state": "FAILURE" });
    let mut list = page(&serde_json::json!([pr(1)]), None);
    list["data"]["repository"]["pullRequests"]["nodes"][0]["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"] =
        serde_json::json!({ "pageInfo": { "hasNextPage": true, "endCursor": "k1" }, "nodes": [passed] });
    let contexts = serde_json::json!({ "pageInfo": { "hasNextPage": false, "endCursor": "k2" }, "nodes": [failed] });
    let rest = serde_json::json!({ "data": { "repository": { "pullRequest": { "commits": { "nodes": [{ "commit": { "statusCheckRollup": { "contexts": contexts } } }] } } } } });
    let answers = lists(&format!("case \"$*\" in *pullRequest\\(number*after=k1*) {} ;; *) {} ;; esac", echo(&rest), echo(&list)), "exit 1");
    let dir = super::pr_diff::gh_repo("pages-checks", &answers);
    let prs = super::fetch_pull_requests(&dir).unwrap();
    assert_eq!(prs[0]["checks"], serde_json::json!({ "state": "failed", "failing": ["deploy"], "running": [] }));
}
