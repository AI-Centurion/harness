use super::*;

#[test]
fn an_issue_holds_the_ticket_description_and_brief_then_a_link_to_the_ticket() {
    assert_eq!(
        ticket_text(7, " Dark mode. ", "## Files\n- a.ts\n"),
        "Dark mode.\n\n## Files\n- a.ts\n\n---\nHarness ticket [T7](https://harness.invalid/queue/7)\n"
    );
}

#[test]
fn a_ticket_without_a_description_starts_with_its_brief() {
    assert_eq!(
        ticket_text(3, "", "Plan"),
        "Plan\n\n---\nHarness ticket [T3](https://harness.invalid/queue/3)\n"
    );
}

#[test]
fn a_failure_to_mark_an_issue_done_is_kept_on_the_completed_item() {
    let conn = db::open(":memory:").unwrap();
    let project = db::create_project(&conn, "p").unwrap().id;
    let id = db::add_queue_item(&conn, &project, "t", &[], "s", false)
        .unwrap()
        .id;
    db::set_jira_url(&conn, id, "https://acme.atlassian.net/browse/ABC-1").unwrap();
    db::archive_queue_item(&conn, id, false).unwrap();
    let db: Db = std::sync::Mutex::new(conn);
    let errors = || with_db(&db, |c| db::issue_errors(c, &project)).unwrap();
    keep_failure(&db, id, Ok(()));
    assert_eq!(errors(), []);
    keep_failure(&db, id, Err("Jira answered: no".into()));
    assert_eq!(errors()[0].error, "Jira answered: no");
}
