use super::*;

const SINCE: &str = "2026-03-01T10:00:00.000Z";

fn comment(id: &str, mine: bool, created_at: &str) -> ThreadComment {
    ThreadComment { id: id.into(), author: if mine { "me" } else { "ana" }.into(), mine, body: format!("comment {id}"), url: format!("https://x/{id}"), created_at: created_at.into() }
}

fn issue(comments: Vec<ThreadComment>) -> FoundItem {
    FoundItem { source: GITHUB.into(), place: "acme/app".into(), item: "7".into(), kind: "issue".into(), title: "Crash".into(), url: "https://github.com/acme/app/issues/7".into(), comments }
}

fn only_thread(conn: &Connection) -> CommentThread {
    let mut open = open_comment_threads(conn).unwrap();
    assert_eq!(open.len(), 1);
    open.pop().unwrap()
}

#[test]
fn an_item_gets_a_tab_only_for_a_comment_from_someone_else_after_the_last_look() {
    let conn = open(":memory:").unwrap();
    record_found_item(&conn, "p", &issue(vec![comment("1", false, "2026-03-01T09:00:00.000Z"), comment("2", true, "2026-03-01T11:00:00.000Z")]), SINCE).unwrap();
    assert!(open_comment_threads(&conn).unwrap().is_empty());
    record_found_item(&conn, "p", &issue(vec![comment("1", false, "2026-03-01T09:00:00.000Z"), comment("3", false, "2026-03-01T11:00:00.000Z")]), SINCE).unwrap();
    let thread = only_thread(&conn);
    assert_eq!((thread.unread, thread.project.as_str(), thread.read_at.as_deref()), (1, "p", Some(SINCE)));
    assert_eq!(comment_thread_comments(&conn, thread.id).unwrap().iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["1", "3"]);
}

#[test]
fn reading_clears_the_unread_count_and_my_own_comments_never_count() {
    let conn = open(":memory:").unwrap();
    record_found_item(&conn, "p", &issue(vec![comment("1", false, "2026-03-01T11:00:00.000Z")]), SINCE).unwrap();
    let id = only_thread(&conn).id;
    read_comment_thread(&conn, id).unwrap();
    record_found_item(&conn, "p", &issue(vec![comment("1", false, "2026-03-01T11:00:00.000Z"), comment("2", true, "2026-03-01T12:00:00.000Z")]), SINCE).unwrap();
    assert_eq!(comment_thread(&conn, id).unwrap().unread, 0);
}

#[test]
fn an_ended_thread_opens_again_only_for_a_newer_comment_from_someone_else() {
    let conn = open(":memory:").unwrap();
    let first = comment("1", false, "2026-03-01T11:00:00.000Z");
    record_found_item(&conn, "p", &issue(vec![first.clone()]), SINCE).unwrap();
    let id = only_thread(&conn).id;
    end_comment_thread(&conn, id).unwrap();
    record_found_item(&conn, "p", &issue(vec![first.clone(), comment("2", true, "2026-03-01T12:00:00.000Z")]), SINCE).unwrap();
    assert!(open_comment_threads(&conn).unwrap().is_empty());
    record_found_item(&conn, "p", &issue(vec![first, comment("3", false, "2026-03-01T13:00:00.000Z")]), SINCE).unwrap();
    assert_eq!(only_thread(&conn).unread, 1);
}

#[test]
fn edited_comments_take_their_new_text_and_deleted_ones_go() {
    let conn = open(":memory:").unwrap();
    record_found_item(&conn, "p", &issue(vec![comment("1", false, "2026-03-01T11:00:00.000Z"), comment("2", false, "2026-03-01T12:00:00.000Z")]), SINCE).unwrap();
    let id = only_thread(&conn).id;
    let edited = ThreadComment { body: "edited".into(), ..comment("1", false, "2026-03-01T11:00:00.000Z") };
    record_found_item(&conn, "p", &FoundItem { title: "Crash on start".into(), ..issue(vec![edited.clone()]) }, SINCE).unwrap();
    assert_eq!(comment_thread_comments(&conn, id).unwrap(), [edited]);
    assert_eq!(comment_thread(&conn, id).unwrap().title, "Crash on start");
}

#[test]
fn comment_times_from_github_and_jira_become_utc_text() {
    assert_eq!(comment_time("2026-03-01T11:00:00Z"), "2026-03-01T11:00:00.000Z");
    assert_eq!(comment_time("2026-03-01T12:00:00.250+0100"), "2026-03-01T11:00:00.250Z");
    assert_eq!(comment_time("not a time"), "not a time");
}

#[test]
fn database_now_gives_the_time_in_the_format_comment_times_are_stored_in() {
    let conn = open(":memory:").unwrap();
    let now = database_now(&conn).unwrap();
    assert_eq!(comment_time(&now), now);
    let age = chrono::Utc::now() - chrono::DateTime::parse_from_rfc3339(&now).unwrap().to_utc();
    assert!(age < chrono::TimeDelta::minutes(1), "{now}");
}

#[test]
fn a_comment_made_at_the_moment_of_the_last_look_opens_no_tab() {
    let conn = open(":memory:").unwrap();
    record_found_item(&conn, "p", &issue(vec![comment("1", false, SINCE)]), SINCE).unwrap();
    assert!(open_comment_threads(&conn).unwrap().is_empty());
}
