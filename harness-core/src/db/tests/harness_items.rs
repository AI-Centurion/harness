use super::*;

#[test]
fn a_harness_item_waits_for_a_triager_keeps_its_model_and_waits_for_the_user() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let fixed = add_harness_item(&conn, &p.id, "Review security", Some("fable")).unwrap();
    let free = add_harness_item(&conn, &p.id, "Deklonk", None).unwrap();
    let item = queue_item(&conn, fixed).unwrap();
    assert_eq!(
        (
            item.state.as_str(),
            item.triager_session_id,
            item.agent_written,
            item.no_automerge
        ),
        ("triaging", None, true, true)
    );
    assert_eq!(
        (item.fixed_model.as_deref(), item.added_by),
        (Some("fable"), None)
    );
    assert_eq!(untriaged(&conn).unwrap(), vec![fixed, free]);
    let added: i64 = conn.query_row("SELECT COUNT(*) FROM queue_events WHERE item_id = ?1 AND kind = 'action' AND detail = 'add'", [fixed], |r| r.get(0)).unwrap();
    assert_eq!(added, 1);
    // The triager's model goes only to the item added without one.
    let brief = Brief {
        name: "n",
        description: "d",
        persona: "",
        model: "opus",
        model_reason: "Small change.",
        size: "small",
        category: "chore",
        automerge: false,
        automerge_reason: "",
        clarify: &[],
    };
    for (id, session) in [(fixed, "s1"), (free, "s2")] {
        start_triage(&conn, id, session, None).unwrap();
        assert!(finish_triage(&conn, id, session, &brief).unwrap());
    }
    let item = queue_item(&conn, fixed).unwrap();
    assert_eq!(
        (item.model.as_deref(), item.model_reason.as_deref()),
        (Some("fable"), Some("Chosen when Harness added it."))
    );
    let item = queue_item(&conn, free).unwrap();
    assert_eq!(
        (
            item.model.as_deref(),
            item.model_reason.as_deref(),
            item.fixed_model
        ),
        (Some("opus"), Some("Small change."), None)
    );
}

#[test]
fn a_pull_request_waits_for_the_user_when_its_first_item_does() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let night = add_harness_item(&conn, &p.id, "Deklonk", None).unwrap();
    let day = add_proposed_queue_item(&conn, &p.id, "Fix").unwrap();
    let pr = |id: i64, n: i64| {
        conn.execute(
            "UPDATE queue_items SET pr_folder = '/r', pr_number = ?2 WHERE id = ?1",
            params![id, n],
        )
        .unwrap()
    };
    pr(night, 1);
    pr(day, 2);
    assert!(pr_waits_for_user(&conn, "/r", 1).unwrap());
    assert!(!pr_waits_for_user(&conn, "/r", 2).unwrap());
    assert!(!pr_waits_for_user(&conn, "/r", 3).unwrap());
    assert!(!pr_waits_for_user(&conn, "/other", 1).unwrap());
}
