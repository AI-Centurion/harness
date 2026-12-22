use serde_json::json;

use super::*;

fn raw(key: &str) -> String {
    json!({ "key": key, "fields": {
        "summary": "Login fails", "labels": ["web"], "created": "2026-01-02T03:04:05.000+0000",
        "description": { "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "On Safari." }] }] },
        "status": { "name": "To Do", "statusCategory": { "key": "new" } }, "issuetype": { "name": "Bug" },
        "priority": { "name": "High" }, "assignee": null, "reporter": { "displayName": "Bo" } } })
    .to_string()
}

#[test]
fn a_list_is_read_page_by_page_up_to_its_limit() {
    let first = format!(r#"{{"issues":[{}],"nextPageToken":"p2"}}"#, raw("ABC-2"));
    let second = format!(r#"{{"issues":[{}],"nextPageToken":"p3"}}"#, raw("ABC-1"));
    let log = fake_curl(&[(200, &first), (200, &second)]);
    let page = search_issues(&login(), "ABC", Assigned::ToMe, &IssueFilters::default(), 2).unwrap();
    let keys: Vec<&str> = page
        .issues
        .iter()
        .filter_map(|i| i["key"].as_str())
        .collect();
    assert_eq!(keys, ["ABC-2", "ABC-1"]);
    assert!(page.more);
    let sent = std::fs::read_to_string(log).unwrap();
    assert!(
        sent.contains(r#"\"nextPageToken\":\"p2\""#)
            && !sent.contains(r#"\"nextPageToken\":\"p3\""#),
        "{sent}"
    );
    assert!(
        sent.contains("assignee = currentUser() ORDER BY created DESC"),
        "{sent}"
    );
}

#[test]
fn a_project_code_cannot_change_the_search() {
    let code = "ABC\" OR project = \"X";
    let filters = IssueFilters::default();
    assert!(search_issues(&login(), code, Assigned::NotToMe, &filters, 50).is_err());
}

#[test]
fn an_issue_comes_with_all_its_comments_and_as_one_message() {
    let comment = |id: &str| json!({ "id": id, "author": { "displayName": "Cy" }, "created": "2026-01-03", "body": { "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Same here." }] }] } });
    let first = json!({ "total": 2, "comments": [comment("10")] }).to_string();
    let second = json!({ "total": 2, "comments": [comment("11")] }).to_string();
    fake_curl(&[(200, &raw("ABC-1")), (200, &first), (200, &second)]);
    let issue = issue(&login(), "ABC-1").unwrap();
    assert_eq!(
        issue["comments"][1]["url"],
        "https://acme.atlassian.net/browse/ABC-1?focusedCommentId=11"
    );
    assert_eq!(
        (&issue["done"], &issue["assignee"]),
        (&json!(false), &json!(null))
    );
    let text = issue["text"].as_str().unwrap();
    assert!(
        text.starts_with(
            "Jira issue ABC-1: Login fails\nhttps://acme.atlassian.net/browse/ABC-1\nType: Bug\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("Labels: web\n\nOn Safari.\n\nComment by Cy:\nSame here.\n"),
        "{text}"
    );
}

#[test]
fn a_comment_is_posted_as_a_document() {
    let log = fake_curl(&[(201, "{}")]);
    assert_eq!(add_comment(&login(), "ABC-1", "Fixed \"it\""), Ok(()));
    assert!(std::fs::read_to_string(log)
        .unwrap()
        .contains(r#"\"text\":\"Fixed \\\"it\\\"\""#));
    assert!(add_comment(&login(), "ABC-1", " \n").is_err());
}

#[test]
fn projects_are_listed_by_code_and_name() {
    let log = fake_curl(&[(
        200,
        r#"{"values":[{"key":"ABC","name":"Alphabet","id":"1"}]}"#,
    )]);
    assert_eq!(
        search_projects(&login(), "alp"),
        Ok(json!([{ "code": "ABC", "name": "Alphabet" }]))
    );
    assert!(std::fs::read_to_string(log).unwrap().contains("query=alp"));
}
