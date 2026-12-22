use super::*;

#[test]
fn a_moved_item_is_triaged_again_at_the_bottom_and_a_working_one_stays() {
    let conn = open(":memory:").unwrap();
    let a = create_project(&conn, "a").unwrap();
    let b = create_project(&conn, "b").unwrap();
    let id = add_proposed_queue_item(&conn, &a.id, "Move me").unwrap();
    add_proposed_queue_item(&conn, &b.id, "One").unwrap();
    add_proposed_queue_item(&conn, &b.id, "Two").unwrap();
    // Held, and set to go back on hold after a triage: the move drops both, as the brief was written for project a.
    conn.execute(
        "UPDATE queue_items SET state = 'hold', hold_after_triage = 1 WHERE id = ?1",
        [id],
    )
    .unwrap();
    move_queue_item_to_project(&conn, id, &b.id, Some("s1")).unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!(
        (
            item.project_id.as_str(),
            item.state.as_str(),
            item.triager_session_id.as_deref()
        ),
        (b.id.as_str(), "triaging", Some("s1"))
    );
    let max: i64 = conn
        .query_row(
            "SELECT MAX(position) FROM queue_items WHERE project_id = ?1",
            [&b.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        conn.query_row(
            "SELECT position FROM queue_items WHERE id = ?1",
            [id],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        max
    );
    let brief = Brief {
        name: "",
        description: "d",
        persona: "",
        model: "",
        model_reason: "",
        size: "",
        category: "",
        automerge: false,
        automerge_reason: "",
        clarify: &[],
    };
    assert!(finish_triage(&conn, id, "s1", &brief).unwrap());
    assert_eq!(queue_item(&conn, id).unwrap().state, "queued");
    conn.execute(
        "UPDATE queue_items SET state = 'working' WHERE id = ?1",
        [id],
    )
    .unwrap();
    assert_eq!(
        move_queue_item_to_project(&conn, id, &a.id, Some("s2")),
        Err("This item can no longer be moved.".into())
    );
    assert_eq!(queue_item(&conn, id).unwrap().project_id, b.id);
}

#[test]
fn review_takes_finished_work_and_passed_checks_and_gives_them_back() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    let set = |state: &str| {
        conn.execute(
            "UPDATE queue_items SET state = ?2, worker_pane = '%1' WHERE id = ?1",
            params![id, state],
        )
        .unwrap()
    };
    let got = || {
        queue_item(&conn, id)
            .map(|i| (i.state, i.worker_pane))
            .unwrap()
    };
    set("working");
    review_work(&conn, id).unwrap();
    assert_eq!(got(), ("review".into(), None));
    rerun_checks(&conn, id).unwrap();
    assert_eq!(got(), ("checks".into(), None));
    set("checks");
    review_checks(&conn, id).unwrap();
    assert_eq!(got(), ("review".into(), None));
    stop_checks(&conn, id).unwrap();
    assert_eq!(got(), ("stopped".into(), None));
    set("queued");
    review_work(&conn, id).unwrap();
    review_checks(&conn, id).unwrap();
    assert_eq!(got(), ("queued".into(), Some("%1".into())));
}

#[test]
fn the_user_moves_an_item_out_of_checks_to_failed_or_the_queue() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    let set = |state: &str| {
        conn.execute(
            "UPDATE queue_items SET state = ?2, worker_pane = '%1', attempts = 2 WHERE id = ?1",
            params![id, state],
        )
        .unwrap()
    };
    let got = || {
        queue_item(&conn, id)
            .map(|i| (i.state, i.worker_pane, i.error))
            .unwrap()
    };
    set("checks");
    assert_eq!(leave_checks_by_hand(&conn, id, "work_failed"), Ok(true));
    assert_eq!(
        got(),
        (
            "work_failed".into(),
            None,
            Some("Marked failed while its checks ran.".into())
        )
    );
    set("checks");
    assert_eq!(leave_checks_by_hand(&conn, id, "queued"), Ok(true));
    assert_eq!(got(), ("queued".into(), None, None));
    assert_eq!(
        conn.query_row(
            "SELECT attempts FROM queue_items WHERE id = ?1",
            [id],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    // Only from checks: a working item keeps its worker.
    set("working");
    assert_eq!(leave_checks_by_hand(&conn, id, "queued"), Ok(false));
    assert_eq!(got().0, "working");
    assert!(leave_checks_by_hand(&conn, id, "review").is_err());
}

#[test]
fn a_proposed_item_is_added_only_from_proposed() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "Do a thing").unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!(
        (item.state.as_str(), item.triager_session_id),
        ("proposed", None)
    );
    confirm_proposed(&conn, id, "s1").unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!(
        (item.state.as_str(), item.triager_session_id.as_deref()),
        ("triaging", Some("s1"))
    );
    // Already triaging: refused, and the triager's session is kept.
    assert!(confirm_proposed(&conn, id, "s2").is_err());
    assert_eq!(
        queue_item(&conn, id).unwrap().triager_session_id.as_deref(),
        Some("s1")
    );
}

#[test]
fn pending_messages_come_back_oldest_first_until_removed() {
    let conn = open(":memory:").unwrap();
    assert_eq!(pending_messages(&conn).unwrap(), []);
    let first = add_pending_message(&conn, 7, "check the logs", false).unwrap();
    let second = add_pending_message(&conn, 3, "and again", true).unwrap();
    let message = |id, item_id, text: &str, harness| PendingMessage {
        id,
        item_id,
        text: text.into(),
        harness,
    };
    assert_eq!(
        pending_messages(&conn).unwrap(),
        [
            message(first, 7, "check the logs", false),
            message(second, 3, "and again", true)
        ]
    );
    remove_pending_message(&conn, first).unwrap();
    assert_eq!(
        pending_messages(&conn).unwrap(),
        [message(second, 3, "and again", true)]
    );
}

#[test]
fn pending_messages_report_a_database_without_their_table() {
    let conn = Connection::open_in_memory().unwrap();
    assert!(add_pending_message(&conn, 1, "hi", false)
        .unwrap_err()
        .contains("pending_messages"));
    assert!(pending_messages(&conn)
        .unwrap_err()
        .contains("pending_messages"));
    assert!(remove_pending_message(&conn, 1)
        .unwrap_err()
        .contains("pending_messages"));
}

#[test]
fn only_a_conversation_pane_names_a_project() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let talk = add_conversation(&conn, &p.id, "hi", &[], "").unwrap();
    set_talking(&conn, talk.id, "%7", "sess", "fable").unwrap();
    assert_eq!(
        talking_conversation(&conn, "%7").unwrap(),
        Some((p.id.clone(), Some("fable".into()), "hi".into()))
    );
    assert_eq!(talking_conversation(&conn, "%8").unwrap(), None);
    assert_eq!(
        cleanup_caller(&conn, "%7").unwrap(),
        Some((p.id, Some("fable".into()), "hi".into()))
    );
}

#[test]
fn a_conversation_ended_while_it_starts_takes_no_pane() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let talk = add_conversation(&conn, &p.id, "hi", &[], "").unwrap();
    archive_queue_item(&conn, talk.id, false).unwrap();
    assert!(!set_talking(&conn, talk.id, "%7", "sess", "fable").unwrap());
}

#[test]
fn a_json_conversation_keeps_its_agent_folder_through_a_terminal_and_back() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let talk = add_conversation(&conn, &p.id, "hi", &[], "").unwrap();
    set_talking(&conn, talk.id, "json:queue-talk-1-fable", "sess", "fable").unwrap();
    let kind = |c: &Connection| {
        queue_item(c, talk.id)
            .map(|i| (i.worker_pane, i.agent_kind, i.agent_folder))
            .unwrap()
    };
    let some = |s: &str| Some(s.to_string());
    assert_eq!(
        kind(&conn),
        (
            some("json:queue-talk-1-fable"),
            some("json"),
            some("queue-talk-1-fable")
        )
    );
    assert_eq!(
        talking_conversation(&conn, "json:queue-talk-1-fable")
            .unwrap()
            .map(|t| t.2),
        some("hi")
    );
    assert!(set_agent_pane(&conn, talk.id, "%4", "terminal").unwrap());
    assert_eq!(
        kind(&conn),
        (some("%4"), some("terminal"), some("queue-talk-1-fable"))
    );
    assert!(set_agent_pane(&conn, talk.id, "json:queue-talk-1-fable", "json").unwrap());
    assert_eq!(
        kind(&conn),
        (
            some("json:queue-talk-1-fable"),
            some("json"),
            some("queue-talk-1-fable")
        )
    );
}

#[test]
fn a_tmux_worker_is_a_terminal_agent_and_stopping_clears_it() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "Fix it").unwrap();
    conn.execute(
        "UPDATE queue_items SET state = 'queued' WHERE id = ?1",
        [id],
    )
    .unwrap();
    assert!(start_work(&conn, id, "%3", "sess", "b", "/w").unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!(
        (item.agent_kind.as_deref(), item.agent_folder),
        (Some("terminal"), None)
    );
    stop_work(&conn, id).unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.worker_pane, item.agent_kind), (None, None));
    // Nothing runs: no pane to move.
    assert!(!set_agent_pane(&conn, id, "%5", "terminal").unwrap());
}

#[test]
fn a_working_pane_is_a_cleanup_caller_and_not_a_conversation() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "Survey\nthe code").unwrap();
    let set = |state: &str| {
        conn.execute(
            "UPDATE queue_items SET state = ?1, worker_pane = '%9', model = 'fable' WHERE id = ?2",
            params![state, id],
        )
        .unwrap()
    };
    set("working");
    assert_eq!(
        cleanup_caller(&conn, "%9").unwrap(),
        Some((p.id, Some("fable".into()), "Survey".into()))
    );
    assert_eq!(talking_conversation(&conn, "%9").unwrap(), None);
    for state in ["triaging", "done"] {
        set(state);
        assert_eq!(cleanup_caller(&conn, "%9").unwrap(), None, "{state}");
    }
}
