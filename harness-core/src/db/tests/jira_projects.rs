use super::*;
use crate::jira::IssueFilters;

const SITE: &str = "https://acme.atlassian.net";

#[test]
fn each_harness_project_keeps_its_own_filters_for_a_jira_project() {
    let conn = open(":memory:").unwrap();
    let filters = IssueFilters {
        epic_key: "ABC-1".into(),
        epic_title: "Payments".into(),
        search_term: "pay".into(),
        label: "mobile".into(),
        jql: "sprint in openSprints()".into(),
    };
    add_jira_project(&conn, "p", SITE, "ABC", "Alphabet", &filters).unwrap();
    add_jira_project(&conn, "q", SITE, "ABC", "Alphabet", &IssueFilters::default()).unwrap();
    let saved = |project: &str| {
        let projects = jira_projects(&conn, project, SITE).unwrap();
        projects.into_iter().map(|p| p.filters).collect::<Vec<_>>()
    };
    assert_eq!(saved("p"), std::slice::from_ref(&filters));
    set_jira_project_filters(&conn, "q", SITE, "ABC", &filters).unwrap();
    set_jira_project_filters(&conn, "p", SITE, "ABC", &IssueFilters::default()).unwrap();
    assert_eq!((saved("p"), saved("q")), (vec![IssueFilters::default()], vec![filters]));
}

#[test]
fn a_jira_project_added_before_filters_has_none() {
    let mut conn = migrations::migrated_until("ADD COLUMN epic_key");
    conn.execute(
        "INSERT INTO jira_projects (project_id, site, code, name, added_at) VALUES ('p', ?1, 'ABC', 'Alphabet', '')",
        [SITE],
    )
    .unwrap();
    migrate(&mut conn).unwrap();
    assert_eq!(jira_projects(&conn, "p", SITE).unwrap()[0].filters, IssueFilters::default());
}
