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
