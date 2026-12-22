use serde_json::{json, Value};

use super::*;

/// The JSON bodies posted, in order, from the requests `fake_curl` wrote down.
fn posted(log: PathBuf) -> Vec<Value> {
    std::fs::read_to_string(log)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("data-raw = "))
        .map(|quoted| {
            let body: String = serde_json::from_str(quoted).unwrap();
            serde_json::from_str(&body).unwrap()
        })
        .collect()
}

fn filters() -> IssueFilters {
    IssueFilters {
        search_term: r#""pay now" C:\tmp"#.into(),
        label: "mobile".into(),
        jql: "status = Open OR status = Closed".into(),
        ..IssueFilters::default()
    }
}

#[test]
fn every_filter_narrows_the_search_and_an_or_stays_in_its_parentheses() {
    let log = fake_curl(&[(200, r#"{"issues":[]}"#), (200, r#"{"issues":[]}"#)]);
    for assigned in [Assigned::ToMe, Assigned::NotToMe] {
        search_issues(&login(), "ABC", assigned, &filters(), 50).unwrap();
    }
    let jql: Vec<Value> = posted(log).iter().map(|body| body["jql"].clone()).collect();
    let narrowed = r#"AND text ~ "\"pay now\" C:\\tmp" AND labels = "mobile" AND (status = Open OR status = Closed) ORDER BY created DESC"#;
    let open = r#"project = "ABC" AND statusCategory != Done"#;
    assert_eq!(
        jql,
        [
            format!("{open} AND assignee = currentUser() {narrowed}"),
            format!("{open} AND (assignee != currentUser() OR assignee IS EMPTY) {narrowed}"),
        ]
    );
}

#[test]
fn an_epic_filter_covers_the_sub_tasks_of_all_its_issues() {
    let first = json!({ "nextPageToken": "p2", "issues": [
        { "key": "ABC-2", "fields": { "subtasks": [{ "key": "ABC-5" }] } }, { "key": "ABC-3", "fields": { "subtasks": [] } } ] });
    let second =
        json!({ "issues": [{ "key": "ABC-4", "fields": { "subtasks": [{ "key": "ABC-6" }] } }] });
    let log = fake_curl(&[
        (200, &first.to_string()),
        (200, &second.to_string()),
        (200, r#"{"issues":[]}"#),
    ]);
    let mut filters = IssueFilters {
        epic_key: "ABC-1".into(),
        ..IssueFilters::default()
    };
    search_issues(&login(), "ABC", Assigned::ToMe, &filters, 50).unwrap();
    let posted = posted(log);
    assert_eq!(posted[0]["jql"], r#"project = "ABC" AND parent = ABC-1"#);
    assert_eq!(posted[1]["nextPageToken"], "p2");
    let jql = posted[2]["jql"].as_str().unwrap();
    assert!(
        jql.contains("AND parent in (ABC-1, ABC-2, ABC-4) ORDER BY"),
        "{jql}"
    );
    filters.epic_key = "ABC-1) OR (project = X".into();
    assert!(search_issues(&login(), "ABC", Assigned::ToMe, &filters, 50).is_err());
}

#[test]
fn jira_checks_the_typed_filters_each_on_its_own() {
    let taken = r#"{"queries":[{"structure":{"where":{}}}]}"#;
    let log = fake_curl(&[(200, taken)]);
    assert_eq!(check_filters(&login(), &filters()), Ok(()));
    assert_eq!(
        posted(log)[0]["queries"],
        json!([
            r#"text ~ "\"pay now\" C:\\tmp""#,
            r#"labels = "mobile""#,
            "status = Open OR status = Closed"
        ])
    );
}

#[test]
fn a_query_jira_rejects_or_with_an_order_by_is_refused() {
    let rejected = r#"{"queries":[{"structure":{"where":{}}},{"errors":["Expecting either 'OR' or 'AND' but got ')'."]}]}"#;
    let ordered = r#"{"queries":[{"structure":{"where":{},"orderBy":{"fields":[]}}}]}"#;
    fake_curl(&[(200, rejected), (200, ordered)]);
    assert_eq!(
        check_filters(&login(), &filters()),
        Err("Jira answered: Expecting either 'OR' or 'AND' but got ')'.".into())
    );
    assert!(check_filters(&login(), &filters())
        .unwrap_err()
        .contains("ORDER BY"));
}

#[test]
fn epics_are_listed_past_the_first_page() {
    let page = |key: &str| json!({ "key": key, "fields": { "summary": "Payments" } });
    fake_curl(&[
        (
            200,
            &json!({ "issues": [page("ABC-9")], "nextPageToken": "p2" }).to_string(),
        ),
        (200, &json!({ "issues": [page("ABC-1")] }).to_string()),
    ]);
    assert_eq!(
        epics(&login(), "ABC"),
        Ok(
            json!([{ "key": "ABC-9", "title": "Payments" }, { "key": "ABC-1", "title": "Payments" }])
        )
    );
    assert!(epics(&login(), "abc").is_err());
}
