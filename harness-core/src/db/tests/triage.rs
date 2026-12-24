use super::*;

#[test]
fn a_brief_with_questions_waits_in_clarify_until_answered() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "Vague").unwrap();
    confirm_proposed(&conn, id, "s0").unwrap();
    let choice = |label: &str| crate::sessions::Choice { label: label.into(), description: String::new() };
    let questions = [crate::sessions::Ask { question: "Which list?".into(), header: "List".into(), options: vec![choice("Archive"), choice("Queue")], multi_select: false }];
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", github_blocker: "", clarify: &questions };
    assert!(finish_triage(&conn, id, "s0", &brief).unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.state.as_str(), item.clarify), ("clarify", questions.to_vec()));
    // Saved before questions had options: plain text, read as a question with none.
    conn.execute(r#"UPDATE queue_items SET clarify = '["Which list?"]' WHERE id = ?1"#, [id]).unwrap();
    assert_eq!(queue_item(&conn, id).unwrap().clarify, [crate::sessions::Ask { options: vec![], header: String::new(), ..questions[0].clone() }]);
    assert!(answer_clarify(&conn, id, "The archive list", "s1").unwrap());
    assert!(!answer_clarify(&conn, id, "again", "s2").unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.state.as_str(), item.text.as_str(), item.clarify.len()), ("triaging", "The archive list", 0));
    assert!(finish_triage(&conn, id, "s1", &Brief { clarify: &[], ..brief }).unwrap());
    assert_eq!(queue_item(&conn, id).unwrap().state, "queued");
}

fn item_in(conn: &Connection, state: &str) -> i64 {
    let p = create_project(conn, state).unwrap();
    let id = add_proposed_queue_item(conn, &p.id, "Old text").unwrap();
    conn.execute(r#"UPDATE queue_items SET state = ?2, clarify = '["Which list?"]', error = 'e' WHERE id = ?1"#, params![id, state]).unwrap();
    id
}

fn hold_after_triage(conn: &Connection, id: i64) -> bool {
    conn.query_row("SELECT hold_after_triage FROM queue_items WHERE id = ?1", [id], |r| r.get(0)).unwrap()
}

#[test]
fn edit_queue_text_replaces_a_proposed_tasks_text_and_leaves_it_proposed() {
    let conn = open(":memory:").unwrap();
    let id = item_in(&conn, "proposed");
    assert!(edit_queue_text(&conn, id, "New text", "s1").unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.state.as_str(), item.text.as_str(), item.triager_session_id), ("proposed", "New text", None));
    assert!(!hold_after_triage(&conn, id));
}

#[test]
fn edit_queue_text_sends_a_queued_held_or_clarify_task_back_to_triage() {
    let conn = open(":memory:").unwrap();
    for state in ["queued", "hold", "clarify"] {
        let id = item_in(&conn, state);
        assert!(edit_queue_text(&conn, id, "New text", "s1").unwrap(), "{state}");
        let item = queue_item(&conn, id).unwrap();
        assert_eq!((item.state.as_str(), item.text.as_str(), item.triager_session_id.as_deref()), ("triaging", "New text", Some("s1")), "{state}");
        assert_eq!((item.clarify.len(), item.error), (0, None), "{state}");
        assert_eq!(hold_after_triage(&conn, id), state == "hold", "{state}");
    }
}

#[test]
fn edit_queue_text_refuses_a_task_no_longer_waiting_and_keeps_its_text() {
    let conn = open(":memory:").unwrap();
    for state in ["working", "checks", "triaging", "failed", "work_failed", "stopped", "talking"] {
        let id = item_in(&conn, state);
        assert!(!edit_queue_text(&conn, id, "New text", "s1").unwrap(), "{state}");
        let item = queue_item(&conn, id).unwrap();
        assert_eq!((item.state.as_str(), item.text.as_str()), (state, "Old text"), "{state}");
    }
}

#[test]
fn a_held_task_edited_goes_back_on_hold_once_triaged_even_after_questions() {
    let conn = open(":memory:").unwrap();
    let id = item_in(&conn, "hold");
    assert!(edit_queue_text(&conn, id, "New text", "s1").unwrap());
    let questions = [crate::sessions::Ask { question: "Which list?".into(), header: String::new(), options: vec![], multi_select: false }];
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", github_blocker: "", clarify: &questions };
    assert!(finish_triage(&conn, id, "s1", &brief).unwrap());
    assert_eq!(queue_item(&conn, id).unwrap().state, "clarify");
    assert!(hold_after_triage(&conn, id));
    assert!(answer_clarify(&conn, id, "The archive list", "s2").unwrap());
    assert!(finish_triage(&conn, id, "s2", &Brief { clarify: &[], ..brief }).unwrap());
    assert_eq!(queue_item(&conn, id).unwrap().state, "hold");
    assert!(!hold_after_triage(&conn, id));
    // Held only once: put back in the queue and edited again, it returns to the queue.
    set_queue_state(&conn, id, "queued").unwrap();
    assert!(edit_queue_text(&conn, id, "Newer text", "s3").unwrap());
    assert!(finish_triage(&conn, id, "s3", &Brief { clarify: &[], ..brief }).unwrap());
    assert_eq!(queue_item(&conn, id).unwrap().state, "queued");
}

#[test]
fn a_brief_wrong_report_waits_in_clarify_with_the_report_until_answered() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "Fix it").unwrap();
    conn.execute("UPDATE queue_items SET state = 'working', worker_pane = 'w' WHERE id = ?1", [id]).unwrap();
    report_brief_wrong(&conn, id, "brief wrong\nWrong file.").unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.state.as_str(), item.clarify.len(), item.worker_report.as_deref(), item.worker_pane), ("clarify", 0, Some("brief wrong\nWrong file."), None));
    assert!(answer_clarify(&conn, id, "Fix it in the other file", "s1").unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.state.as_str(), item.worker_report.as_deref()), ("triaging", Some("brief wrong\nWrong file.")));
}

#[test]
fn a_cleanup_item_waits_for_a_triager_and_stays_a_chore() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let mine = add_proposed_queue_item(&conn, &p.id, "Mine").unwrap();
    confirm_proposed(&conn, mine, "s0").unwrap();
    let id = add_cleanup_item(&conn, &p.id, "Remove dead code", "Talk about the queue").unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.state.as_str(), item.category.as_deref(), item.added_by.as_deref()), ("triaging", Some("chore"), Some("Talk about the queue")));
    assert_eq!(untriaged(&conn).unwrap(), vec![id]);
    start_triage(&conn, id, "s1", None).unwrap();
    assert!(untriaged(&conn).unwrap().is_empty());
    // The triager cannot make it anything but a chore; the user's items keep the triager's category.
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", github_blocker: "", clarify: &[] };
    assert!(finish_triage(&conn, id, "s1", &brief).unwrap());
    assert!(finish_triage(&conn, mine, "s0", &brief).unwrap());
    assert_eq!(queue_item(&conn, id).unwrap().category.as_deref(), Some("chore"));
    assert_eq!(queue_item(&conn, mine).unwrap().category.as_deref(), Some("feature"));
    // An agent wrote both; each takes the triager's description and keeps its own text.
    assert_eq!(queue_item(&conn, id).unwrap().description.as_deref(), Some("d"));
    assert_eq!(queue_item(&conn, mine).unwrap().description.as_deref(), Some("d"));
    let two = add_cleanup_item(&conn, &p.id, "Survey the code \r\nin depth", "t").unwrap();
    start_triage(&conn, two, "s2", None).unwrap();
    assert!(finish_triage(&conn, two, "s2", &brief).unwrap());
    assert_eq!(queue_item(&conn, two).unwrap().description.as_deref(), Some("d"));
    assert_eq!(queue_item(&conn, two).unwrap().text, "Survey the code \r\nin depth");
    // The user's item takes the triager's description.
    let user = add_queue_item(&conn, &p.id, "Users wording", &[], "s3", false).unwrap();
    assert!(!user.agent_written);
    assert!(finish_triage(&conn, user.id, "s3", &brief).unwrap());
    assert_eq!(queue_item(&conn, user.id).unwrap().description.as_deref(), Some("d"));
}

#[test]
fn finish_triage_saves_whether_the_item_may_merge_by_itself_and_why() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s1", false).unwrap().id;
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: true, automerge_reason: "A pure function with tests.", github_blocker: "", clarify: &[] };
    assert!(finish_triage(&conn, id, "s1", &brief).unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.automerge, item.automerge_reason.as_deref()), (true, Some("A pure function with tests.")));
    // A rewrite can take the flag away, and an empty reason is saved as none.
    start_triage(&conn, id, "s2", Some("Touch the UI too")).unwrap();
    assert!(finish_triage(&conn, id, "s2", &Brief { automerge: false, automerge_reason: "", ..brief }).unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.automerge, item.automerge_reason), (false, None));
    // The user's flame turns it on and off whatever the triager said.
    set_automerge(&conn, id, true).unwrap();
    assert!(queue_item(&conn, id).unwrap().automerge);
    set_automerge(&conn, id, false).unwrap();
    assert!(!queue_item(&conn, id).unwrap().automerge);
}

#[test]
fn each_triage_replaces_why_the_item_cannot_run_on_github() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s1", false).unwrap().id;
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", github_blocker: "It needs Xcode.", clarify: &[] };
    assert!(finish_triage(&conn, id, "s1", &brief).unwrap());
    assert_eq!(queue_item(&conn, id).unwrap().github_blocker.as_deref(), Some("It needs Xcode."));
    start_triage(&conn, id, "s2", Some("Only the docs")).unwrap();
    assert!(finish_triage(&conn, id, "s2", &Brief { github_blocker: "", ..brief }).unwrap());
    assert_eq!(queue_item(&conn, id).unwrap().github_blocker, None);
}

#[test]
fn a_requested_change_goes_to_the_triager_and_its_new_brief_goes_to_the_bottom() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", github_blocker: "", clarify: &[] };
    let first = add_queue_item(&conn, &p.id, "First", &[], "s1", false).unwrap().id;
    let second = add_queue_item(&conn, &p.id, "Second", &[], "s2", false).unwrap().id;
    assert!(finish_triage(&conn, first, "s1", &brief).unwrap());
    assert!(finish_triage(&conn, second, "s2", &brief).unwrap());
    let position = |id| conn.query_row("SELECT position FROM queue_items WHERE id = ?1", [id], |r| r.get::<_, i64>(0)).unwrap();
    assert!(position(first) < position(second));
    set_queue_state(&conn, first, "hold").unwrap();
    start_triage(&conn, first, "s3", Some("Use the other file")).unwrap();
    let item = queue_item(&conn, first).unwrap();
    assert_eq!((item.state.as_str(), item.note.as_deref()), ("triaging", Some("Use the other file")));
    // A retry keeps the note of the run it retries.
    start_triage(&conn, first, "s4", None).unwrap();
    assert_eq!(queue_item(&conn, first).unwrap().note.as_deref(), Some("Use the other file"));
    assert!(finish_triage(&conn, first, "s4", &brief).unwrap());
    let item = queue_item(&conn, first).unwrap();
    assert_eq!((item.state.as_str(), item.note.as_deref()), ("queued", None));
    assert!(position(first) > position(second));
}

#[test]
fn edit_queue_brief_sends_a_task_no_worker_has_taken_back_to_triage_marked_edited() {
    let conn = open(":memory:").unwrap();
    for state in ["queued", "hold", "triaging", "failed", "work_failed", "stopped"] {
        let id = item_in(&conn, state);
        assert!(edit_queue_brief(&conn, id, "s1").unwrap(), "{state}");
        let item = queue_item(&conn, id).unwrap();
        assert_eq!((item.state.as_str(), item.triager_session_id.as_deref(), item.brief_edited, item.error), ("triaging", Some("s1"), true, None), "{state}");
        assert_eq!(hold_after_triage(&conn, id), state == "hold", "{state}");
    }
}

#[test]
fn edit_queue_brief_refuses_a_task_a_worker_has_taken_or_that_waits_elsewhere() {
    let conn = open(":memory:").unwrap();
    for state in ["working", "checks", "review", "clarify", "proposed", "talking"] {
        let id = item_in(&conn, state);
        assert!(!edit_queue_brief(&conn, id, "s1").unwrap(), "{state}");
        let item = queue_item(&conn, id).unwrap();
        assert_eq!((item.state.as_str(), item.brief_edited), (state, false), "{state}");
    }
}

#[test]
fn a_saved_brief_clears_the_edited_mark() {
    let conn = open(":memory:").unwrap();
    let id = item_in(&conn, "queued");
    assert!(edit_queue_brief(&conn, id, "s1").unwrap());
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", github_blocker: "", clarify: &[] };
    assert!(finish_triage(&conn, id, "s1", &brief).unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.state.as_str(), item.brief_edited), ("queued", false));
}

#[test]
fn the_text_changes_in_place_until_a_worker_starts() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "Old", &[], "s1", false).unwrap().id;
    // An item for a pull request has a branch before any worker starts.
    conn.execute("UPDATE queue_items SET state = 'queued', branch = 'b1' WHERE id = ?1", [id]).unwrap();
    assert!(set_text_before_start(&conn, id, "New").unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.state.as_str(), item.text.as_str(), item.worker_started), ("queued", "New", false));
    // A start that failed gave it no worker.
    fail_work(&conn, id, "queued", "No runner").unwrap();
    fail_work(&conn, id, "queued", "No runner").unwrap();
    assert_eq!(queue_item(&conn, id).unwrap().state, "work_failed");
    assert!(set_text_before_start(&conn, id, "Newer").unwrap());
    retry_work(&conn, id).unwrap();
    start_work(&conn, id, "%1", "s2", "branch", "").unwrap();
    assert!(!set_text_before_start(&conn, id, "Late").unwrap());
    // Stopped, then queued again: a worker has started on it all the same.
    stop_work(&conn, id).unwrap();
    assert!(!set_text_before_start(&conn, id, "Late").unwrap());
    retry_work(&conn, id).unwrap();
    assert!(!set_text_before_start(&conn, id, "Late").unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.text.as_str(), item.worker_started), ("Newer", true));
}

#[test]
fn an_archived_item_keeps_its_text() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "Old").unwrap();
    archive_queue_item(&conn, id, true).unwrap();
    assert!(!set_text_before_start(&conn, id, "New").unwrap());
}
