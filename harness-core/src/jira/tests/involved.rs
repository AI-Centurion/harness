use serde_json::{json, Value};

use super::*;

fn hit(key: &str, reporter: &str) -> Value {
    json!({ "key": key, "fields": { "summary": format!("About {key}"), "reporter": { "accountId": reporter }, "assignee": null, "description": null } })
}

fn comment(id: &str, author: &str, kind: &str, text: Value) -> Value {
    json!({ "id": id, "author": { "displayName": author, "accountId": author, "accountType": kind }, "created": "2026-03-01T12:00:00.000+0100",
        "body": { "type": "doc", "content": [{ "type": "paragraph", "content": [text] }] } })
}

#[test]
fn it_keeps_the_issues_that_mention_or_were_reported_by_me_without_apps_comments() {
    let search = json!({ "issues": [hit("ABC-1", "bo"), hit("ABC-2", "bo"), hit("ABC-3", "me")] }).to_string();
    let mention = json!({ "type": "mention", "attrs": { "id": "me" } });
    let first = json!({ "total": 2, "comments": [comment("10", "bo", "atlassian", mention), comment("11", "bot", "app", json!({ "type": "text", "text": "Deployed" }))] }).to_string();
    let second = json!({ "total": 1, "comments": [comment("20", "bo", "atlassian", json!({ "type": "text", "text": "Hi" }))] }).to_string();
    let third = json!({ "total": 0, "comments": [] }).to_string();
    let log = fake_curl(&[(200, &search), (200, &first), (200, &second), (200, &third)]);
    let items = involved_issues(&login(), &["ABC".into(), "x\" OR".into()], &chrono::Utc::now().to_rfc3339(), "me").unwrap();
    let shown: Vec<_> = items.iter().map(|i| (i.item.as_str(), i.place.as_str(), i.comments.len())).collect();
    assert_eq!(shown, [("ABC-1", "ABC", 1), ("ABC-3", "ABC", 0)]);
    assert_eq!((items[0].comments[0].created_at.as_str(), items[0].comments[0].mine), ("2026-03-01T11:00:00.000Z", false));
    let sent = std::fs::read_to_string(log).unwrap();
    assert!(sent.contains(r#"project in (\\\"ABC\\\") AND updated >= -10m"#), "{sent}");
}
