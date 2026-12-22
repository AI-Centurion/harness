use super::*;

#[test]
fn a_task_keeps_its_agent_name_and_no_name_is_given_twice() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let a = add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    let b = add_proposed_queue_item(&conn, &p.id, "Two").unwrap();
    assert_eq!(name_agent(&conn, a, 0).unwrap(), "achy-adder");
    // A restart keeps the name, whatever pair it would start from.
    assert_eq!(name_agent(&conn, a, 7).unwrap(), "achy-adder");
    assert_eq!(name_agent(&conn, b, 0).unwrap(), "achy-ant");
    assert_eq!(
        queue_item(&conn, b).unwrap().agent_name.as_deref(),
        Some("achy-ant")
    );
    // An archived task's name stays taken.
    archive_queue_item(&conn, a, true).unwrap();
    let c = add_proposed_queue_item(&conn, &p.id, "Three").unwrap();
    assert_eq!(name_agent(&conn, c, 0).unwrap(), "achy-ape");
    set_agent_session(&conn, "achy-ant", "s-1").unwrap();
    let row: (i64, String) = conn
        .query_row(
            "SELECT task_id, session_id FROM agent_names WHERE name = 'achy-ant'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(row, (b, "s-1".into()));
    assert!(name_agent(&conn, 999, 0).is_err());
}

#[test]
fn a_taken_tree_leaves_the_task_and_is_recorded_on_it() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    set_worktree(&conn, id, Some("/wt-1-odd-yak")).unwrap();
    take_tree(&conn, id, "/wt-1-odd-yak").unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!(
        (item.worktree, item.taken_tree.as_deref()),
        (None, Some("/wt-1-odd-yak"))
    );
    // Once the worker has a tree again, nothing of its is taken.
    set_worktree(&conn, id, Some("/wt-3-odd-yak")).unwrap();
    forget_taken_tree(&conn, id).unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!(
        (item.worktree.as_deref(), item.taken_tree),
        (Some("/wt-3-odd-yak"), None)
    );
}
