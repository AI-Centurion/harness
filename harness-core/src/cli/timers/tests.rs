use super::*;

fn talking(conn: &Connection, project: &str, pane: &str) -> i64 {
    let item = db::add_conversation(conn, project, "Check", &[], "chat").unwrap();
    db::set_talking(conn, item.id, pane, "s", "opus").unwrap();
    item.id
}

#[test]
fn a_timer_belongs_to_the_callers_conversation_else_to_the_project_of_its_folder() {
    let conn = db::open(":memory:").unwrap();
    let (a, b) = (
        db::create_project(&conn, "a").unwrap().id,
        db::create_project(&conn, "b").unwrap().id,
    );
    talking(&conn, &a, "%3");
    db::add_project_context(&conn, &b, "/repo").unwrap();
    assert_eq!(caller_project(&conn, Some("%3"), Some("/repo")).unwrap(), a);
    assert_eq!(caller_project(&conn, Some("%9"), Some("/repo")).unwrap(), b);
    assert_eq!(caller_project(&conn, None, Some("/repo")).unwrap(), b);
    assert!(caller_project(&conn, None, Some("/elsewhere"))
        .unwrap_err()
        .starts_with("No project has this folder"));
    assert!(caller_project(&conn, None, None).is_err());
    db::add_project_context(&conn, &a, "/repo").unwrap();
    assert!(caller_project(&conn, None, Some("/repo"))
        .unwrap_err()
        .starts_with("More than one project"));
}

#[test]
fn a_finding_goes_to_the_run_that_started_the_callers_conversation() {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap().id;
    let timer = db::add_timer(&conn, &p, "* * * * *", "Look").unwrap();
    let run = db::record_timer_run(&conn, timer.id).unwrap();
    let item = talking(&conn, &p, "%4");
    assert!(caller_run(&conn, Some("%4"))
        .unwrap_err()
        .starts_with("No timer started this conversation"));
    db::set_run_item(&conn, run, item).unwrap();
    assert_eq!(caller_run(&conn, Some("%4")).unwrap(), run);
    assert!(caller_run(&conn, Some("%5"))
        .unwrap_err()
        .starts_with("This pane is not"));
    assert!(caller_run(&conn, None)
        .unwrap_err()
        .starts_with("Not run by Harness"));
}
