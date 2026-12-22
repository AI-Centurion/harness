use super::*;

#[test]
fn the_system_project_is_made_hidden_once_and_found_again() {
    let conn = open(":memory:").unwrap();
    let shown = create_project(&conn, "p").unwrap();
    let system = system_project(&conn).unwrap();
    assert_eq!(
        (system.name.as_str(), system.hidden, system.archived),
        (SYSTEM_PROJECT, true, false)
    );
    assert_eq!(system_project(&conn).unwrap().id, system.id);
    let ids = |ps: Vec<Project>| ps.into_iter().map(|p| p.id).collect::<Vec<_>>();
    assert_eq!(
        ids(visible_projects(&conn, true).unwrap()),
        vec![shown.id.clone()]
    );
    assert!(ids(list_projects(&conn, false).unwrap()).contains(&system.id));
}

#[test]
fn a_shown_project_named_system_is_not_taken_for_the_hidden_one() {
    let conn = open(":memory:").unwrap();
    let mine = create_project(&conn, SYSTEM_PROJECT).unwrap();
    assert!(!mine.hidden);
    assert_ne!(system_project(&conn).unwrap().id, mine.id);
}

#[test]
fn a_project_row_reads_as_not_automatic_and_above_the_line_before_its_settings_are_read() {
    let conn = open(":memory:").unwrap();
    let id = create_project(&conn, "p").unwrap().id;
    let row = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM projects WHERE id = ?1"),
            [&id],
            to_project,
        )
        .unwrap();
    assert_eq!(
        (row.hidden, row.automatic, row.below_line),
        (false, false, false)
    );
}

#[test]
fn a_conversation_has_no_role_until_one_is_set() {
    let conn = open(":memory:").unwrap();
    let system = system_project(&conn).unwrap();
    let item = add_conversation(&conn, &system.id, "hi", &[], "chat").unwrap();
    assert_eq!(item.role, None);
    set_item_role(&conn, item.id, ROLE_ISSUE_REPORT).unwrap();
    assert_eq!(
        queue_item(&conn, item.id).unwrap().role.as_deref(),
        Some(ROLE_ISSUE_REPORT)
    );
}

#[test]
fn the_newest_conversation_with_a_role_is_found() {
    let conn = open(":memory:").unwrap();
    let system = system_project(&conn).unwrap();
    assert_eq!(newest_with_role(&conn, ROLE_ISSUE_REPORT).unwrap(), None);
    let ids: Vec<i64> = (0..3)
        .map(|_| {
            add_conversation(&conn, &system.id, "hi", &[], "chat")
                .unwrap()
                .id
        })
        .collect();
    set_item_role(&conn, ids[0], ROLE_ISSUE_REPORT).unwrap();
    set_item_role(&conn, ids[1], ROLE_ISSUE_REPORT).unwrap();
    set_item_role(&conn, ids[2], ROLE_SLACK).unwrap();
    assert_eq!(
        newest_with_role(&conn, ROLE_ISSUE_REPORT).unwrap(),
        Some(ids[1])
    );
}
