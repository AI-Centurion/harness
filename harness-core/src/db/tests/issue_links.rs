use super::*;

#[test]
fn an_item_keeps_the_issue_it_was_made_from_and_others_have_none() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let linked = add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap().id;
    let other = add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap().id;
    set_issue_url(&conn, linked, "https://github.com/o/r/issues/4").unwrap();
    assert_eq!(issue_url(&conn, linked).unwrap().as_deref(), Some("https://github.com/o/r/issues/4"));
    assert_eq!(issue_url(&conn, other).unwrap(), None);
    assert_eq!(issue_url(&conn, 999).unwrap(), None);
}

#[test]
fn a_jira_issue_is_taken_while_its_item_is_live_and_just_after_it_is_completed() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let url = "https://acme.atlassian.net/browse/ABC-1";
    let add = || {
        let id = add_queue_item(&conn, &p.id, "t", &[], "s", false)
            .unwrap()
            .id;
        set_jira_url(&conn, id, url).unwrap();
        id
    };
    let taken = || taken_jira_urls(&conn).unwrap();
    let deleted = add();
    assert_eq!(
        (taken(), live_jira_item(&conn, url).unwrap()),
        (vec![url.to_string()], Some(deleted))
    );
    archive_queue_item(&conn, deleted, true).unwrap();
    assert_eq!(
        (taken(), live_jira_item(&conn, url).unwrap()),
        (vec![], None)
    );

    let completed = add();
    archive_queue_item(&conn, completed, false).unwrap();
    assert_eq!(taken(), [url]);
    set_issue_error(&conn, completed, "Jira answered: no").unwrap();
    assert_eq!(taken(), [""; 0]);
    let item = &archived_queue_items(&conn, &p.id, false, &ArchivePage::ALL).unwrap()[0].item;
    assert_eq!(
        (item.jira_url.as_deref(), item.issue_error.as_deref()),
        (Some(url), Some("Jira answered: no"))
    );
    let error = IssueError {
        id: completed,
        url: url.into(),
        error: "Jira answered: no".into(),
    };
    assert_eq!(issue_errors(&conn, &p.id).unwrap(), [error]);
    clear_issue_error(&conn, completed).unwrap();
    assert_eq!(issue_errors(&conn, &p.id).unwrap(), []);
}

#[test]
fn a_listed_issue_does_not_replace_one_saved_with_its_comments() {
    let conn = open(":memory:").unwrap();
    let url = "https://acme.atlassian.net/browse/ABC-1";
    save_listed_issue(&conn, url, "listed").unwrap();
    assert_eq!(issue_view(&conn, url).unwrap().as_deref(), Some("listed"));
    save_issue_view(&conn, url, "whole").unwrap();
    save_listed_issue(&conn, url, "listed").unwrap();
    assert_eq!(issue_view(&conn, url).unwrap().as_deref(), Some("whole"));
    delete_issue_views(&conn, "https://acme.atlassian.net").unwrap();
    assert_eq!(issue_view(&conn, url).unwrap(), None);
}

#[test]
fn jira_projects_are_listed_per_project_and_go_with_it() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let site = "https://acme.atlassian.net";
    add_jira_project(&conn, &p.id, site, "ABC", "Alphabet", &Default::default()).unwrap();
    add_jira_project(&conn, &p.id, site, "XY", "Plane", &Default::default()).unwrap();
    add_jira_project(&conn, &p.id, site, "ABC", "Letters", &Default::default()).unwrap();
    let codes = |site: &str| {
        jira_projects(&conn, &p.id, site)
            .unwrap()
            .into_iter()
            .map(|j| (j.code, j.name))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        codes(site),
        [
            ("ABC".into(), "Letters".into()),
            ("XY".into(), "Plane".into())
        ]
    );
    assert_eq!(codes("https://other.atlassian.net"), []);
    remove_jira_project(&conn, &p.id, site, "XY").unwrap();
    assert_eq!(codes(site).len(), 1);
    delete_project(&conn, &p.id).unwrap();
    assert_eq!(codes(site), []);
}
