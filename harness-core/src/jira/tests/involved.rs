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

fn requested_urls(log: &std::path::Path) -> String {
    std::fs::read_to_string(log).unwrap_or_default()
}

#[test]
fn it_keeps_the_issues_assigned_to_me_mentioning_me_or_commented_on_by_me() {
    let mut assigned = hit("ABC-4", "bo");
    assigned["fields"]["assignee"] = json!({ "accountId": "me" });
    let mut described = hit("ABC-5", "bo");
    described["fields"]["description"] = json!({ "type": "doc", "content": [{ "type": "mention", "attrs": { "id": "me" } }] });
    let search = json!({ "issues": [assigned, described, hit("ABC-6", "bo"), hit("ABC-7", "bo")] }).to_string();
    let none = json!({ "total": 0, "comments": [] }).to_string();
    let mine = json!({ "total": 1, "comments": [comment("60", "me", "atlassian", json!({ "type": "text", "text": "On it" }))] }).to_string();
    let other = json!({ "total": 1, "comments": [comment("70", "bo", "atlassian", json!({ "type": "mention", "attrs": { "id": "cy" } }))] }).to_string();
    fake_curl(&[(200, &search), (200, &none), (200, &none), (200, &mine), (200, &other)]);
    let items = involved_issues(&login(), &["ABC".into()], &chrono::Utc::now().to_rfc3339(), "me").unwrap();
    assert_eq!(items.iter().map(|i| i.item.as_str()).collect::<Vec<_>>(), ["ABC-4", "ABC-5", "ABC-6"]);
    let comment = &items[2].comments[0];
    assert_eq!((comment.id.as_str(), comment.author.as_str(), comment.mine, comment.body.as_str()), ("60", "me", true, "On it"));
    assert_eq!((items[0].source.as_str(), items[0].kind.as_str(), items[0].title.as_str(), items[0].url.as_str()), ("jira", "issue", "About ABC-4", "https://acme.atlassian.net/browse/ABC-4"));
}

#[test]
fn it_searches_nothing_without_a_project_and_refuses_a_last_look_that_is_not_a_time() {
    let log = fake_curl(&[]);
    assert!(involved_issues(&login(), &["x\" OR".into()], "yesterday", "me").unwrap().is_empty());
    assert_eq!(involved_issues(&login(), &["ABC".into()], "yesterday", "me").unwrap_err(), "yesterday is not a time: premature end of input");
    assert_eq!(requested_urls(&log), "");
}

#[test]
fn it_asks_for_the_minutes_since_the_last_look_plus_ten() {
    let log = fake_curl(&[(200, &json!({ "issues": [] }).to_string())]);
    let an_hour_ago = (chrono::Utc::now() - chrono::Duration::minutes(60)).to_rfc3339();
    involved_issues(&login(), &["ABC".into(), "WEB".into()], &an_hour_ago, "me").unwrap();
    let sent = std::fs::read_to_string(log).unwrap();
    assert!(sent.contains(r#"project in (\\\"ABC\\\", \\\"WEB\\\") AND updated >= -70m ORDER BY updated DESC"#), "{sent}");
}

#[test]
fn issue_comments_reads_an_issues_comments_without_apps() {
    let answer = json!({ "total": 2, "comments": [comment("1", "bo", "atlassian", json!({ "type": "text", "text": "Hi" })), comment("2", "bot", "app", json!({ "type": "text", "text": "Deployed" }))] }).to_string();
    let log = fake_curl(&[(200, &answer)]);
    let comments = issue_comments(&login(), "ABC-1", "me").unwrap();
    assert_eq!(comments.iter().map(|c| (c.id.as_str(), c.body.as_str())).collect::<Vec<_>>(), [("1", "Hi")]);
    assert!(comments[0].url.contains("ABC-1"), "{}", comments[0].url);
    assert!(requested_urls(&log).contains("/rest/api/3/issue/ABC-1/comment"));
}

#[test]
fn my_account_id_gives_the_signed_in_users_account_id() {
    let log = fake_curl(&[(200, r#"{"accountId":"5b10"}"#), (200, "{}")]);
    assert_eq!(my_account_id(&login()).unwrap(), "5b10");
    assert!(requested_urls(&log).contains("/rest/api/3/myself"));
    assert_eq!(my_account_id(&login()).unwrap_err(), "Jira gave no account id for the signed-in user.");
}
