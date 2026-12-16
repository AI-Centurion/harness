use super::*;

// Expected outputs are what the TypeScript `span`, `tokens`, `timesLine` and `usageLine` gave for the same input.
#[test]
fn span_reads_as_the_largest_units() {
    let cases = [(0.0, "0 s"), (0.4, "0 s"), (40.0, "40 s"), (59.6, "60 s"), (89.0, "1 min"), (720.0, "12 min"), (3600.0, "1 h"), (3629.0, "1 h"), (3631.0, "1 h 1 min"), (11100.0, "3 h 5 min"), (86370.0, "1 d"), (86400.0, "1 d"), (183600.0, "2 d 3 h"), (185000.0, "2 d 3 h")];
    for (s, want) in cases {
        assert_eq!(span(s), want, "{s}");
    }
}

#[test]
fn tokens_read_as_short_numbers_and_ties_round_up() {
    let cases = [(0, "0"), (950, "950"), (999, "999"), (1000, "1k"), (1499, "1k"), (1500, "2k"), (12345, "12k"), (999499, "999k"), (999500, "1000k"), (1000000, "1.0M"), (1150000, "1.1M"), (1250000, "1.3M"), (1750000, "1.8M"), (3449999, "3.4M"), (3450000, "3.5M")];
    for (n, want) in cases {
        assert_eq!(tokens(n), want, "{n}");
    }
}

fn sample_times() -> (Times, Times) {
    let touches = |t: &[(&str, i64)]| t.iter().map(|(k, n)| (k.to_string(), *n)).collect();
    let a = Times { total: 7300.0, queued: 90.0, working: 1800.0, waiting: 400.0, questions: vec![30.0, 600.0], conflict: 120.0, checks: 900.0, checks_runs: 2, checks_failed: 1, fixing: 300.0, touches: touches(&[("add", 1), ("merge", 1)]) };
    let b = Times { total: 3000.0, working: 2000.0, questions: vec![45.0], checks: 200.0, checks_runs: 1, touches: touches(&[("add", 2), ("answer", 1)]), ..Times::default() };
    (a, b)
}

#[test]
fn times_line_lists_the_parts_that_are_not_zero() {
    let (a, b) = sample_times();
    assert_eq!(times_line(&Times::default()), "total 0 s");
    assert_eq!(
        times_line(&a),
        "total 2 h 2 min · queued 2 min · working 30 min · waiting for you 7 min · 2 questions (30 s, 10 min) · in conflict 2 min · checks 15 min over 2 runs, 1 failed · fixing checks 5 min · your actions: add 1, merge 1"
    );
    assert_eq!(times_line(&b), "total 50 min · working 33 min · 1 question (45 s) · checks 3 min over 1 run · your actions: add 2, answer 1");
    // The TypeScript listed a group's actions in the order first seen ("add 3, merge 1, answer 1"); here they are sorted, as on each item.
    assert_eq!(
        times_line(&sum_times([a, b].iter())),
        "total 2 h 52 min · queued 2 min · working 1 h 3 min · waiting for you 7 min · 3 questions (30 s, 10 min, 45 s) · in conflict 2 min · checks 18 min over 3 runs, 1 failed · fixing checks 5 min · your actions: add 3, answer 1, merge 1"
    );
}

#[test]
fn usage_line_is_empty_without_sessions_and_sums_over_a_group() {
    let u1 = ItemUsage { models: vec!["opus".into()], input: 950, output: 12345, cache_read: 3450000, cache_write: 1250000, agent_secs: 1500.0, sessions: 1 };
    let u2 = ItemUsage { models: vec!["fable".into(), "opus".into()], input: 100, output: 400, agent_secs: 200.0, sessions: 2, ..ItemUsage::default() };
    let u3 = ItemUsage { agent_secs: 10.0, sessions: 1, ..ItemUsage::default() };
    assert_eq!(usage_line(&ItemUsage::default()), "");
    assert_eq!(usage_line(&u1), "opus · agent 25 min over 1 session · tokens in 950, out 12k, cache read 3.5M, cache write 1.3M");
    assert_eq!(usage_line(&u2), "fable, opus · agent 3 min over 2 sessions · tokens in 100, out 400, cache read 0, cache write 0");
    assert_eq!(usage_line(&u3), "agent 10 s over 1 session · tokens in 0, out 0, cache read 0, cache write 0");
    let sum = sum_usage([u1, u2, ItemUsage::default()].iter());
    assert_eq!(usage_line(&sum), "opus, fable · agent 28 min over 3 sessions · tokens in 1k, out 13k, cache read 3.5M, cache write 1.3M");
}

#[test]
fn saved_rules_for_an_orchestrator_are_deleted_and_others_kept() {
    let conn = open(":memory:").unwrap();
    set_setting(&conn, "rules", "# Rules\nYou are the Orchestrator: the session the user talks to.").unwrap();
    forget_orchestrator_rules(&conn).unwrap();
    assert_eq!(get_setting(&conn, "rules").unwrap(), None);
    set_setting(&conn, "rules", "# Rules\nNever push to main.").unwrap();
    forget_orchestrator_rules(&conn).unwrap();
    assert_eq!(get_setting(&conn, "rules").unwrap().as_deref(), Some("# Rules\nNever push to main."));
}

#[test]
fn a_new_head_replaces_the_verdict() {
    let conn = open(":memory:").unwrap();
    save_verdict(&conn, "/r", 7, "aaa", true, "Small.").unwrap();
    save_verdict(&conn, "/r", 7, "bbb", false, "Schema.").unwrap();
    save_verdict(&conn, "/r", 8, "ccc", true, "Small.").unwrap();
    let mut v = verdicts(&conn).unwrap();
    v.sort_by_key(|v| v.number);
    let got: Vec<_> = v.iter().map(|v| (v.number, v.head.as_str(), v.yes, v.reason.as_str(), v.age < 5)).collect();
    assert_eq!(got, [(7, "bbb", false, "Schema.", true), (8, "ccc", true, "Small.", true)]);
    delete_verdict(&conn, "/r", 7).unwrap();
    assert_eq!(verdicts(&conn).unwrap().len(), 1);
}

#[test]
fn a_saved_pr_view_is_replaced_by_the_next_and_deleted() {
    let conn = open(":memory:").unwrap();
    assert_eq!(pr_view(&conn, "/r", 7).unwrap(), None);
    save_pr_view(&conn, "/r", 7, "{\"a\":1}").unwrap();
    save_pr_view(&conn, "/r", 7, "{\"a\":2}").unwrap();
    save_pr_view(&conn, "/s", 7, "{\"a\":3}").unwrap();
    assert_eq!(pr_view(&conn, "/r", 7).unwrap().as_deref(), Some("{\"a\":2}"));
    delete_pr_view(&conn, "/r", 7).unwrap();
    assert_eq!(pr_view(&conn, "/r", 7).unwrap(), None);
    assert!(pr_view(&conn, "/s", 7).unwrap().is_some());
}

#[test]
fn a_moved_item_is_triaged_again_at_the_bottom_and_a_working_one_stays() {
    let conn = open(":memory:").unwrap();
    let a = create_project(&conn, "a").unwrap();
    let b = create_project(&conn, "b").unwrap();
    let id = add_proposed_queue_item(&conn, &a.id, "Move me").unwrap();
    add_proposed_queue_item(&conn, &b.id, "One").unwrap();
    add_proposed_queue_item(&conn, &b.id, "Two").unwrap();
    // Held, and set to go back on hold after a triage: the move drops both, as the brief was written for project a.
    conn.execute("UPDATE queue_items SET state = 'hold', hold_after_triage = 1 WHERE id = ?1", [id]).unwrap();
    move_queue_item_to_project(&conn, id, &b.id, Some("s1")).unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.project_id.as_str(), item.state.as_str(), item.triager_session_id.as_deref()), (b.id.as_str(), "triaging", Some("s1")));
    let max: i64 = conn.query_row("SELECT MAX(position) FROM queue_items WHERE project_id = ?1", [&b.id], |r| r.get(0)).unwrap();
    assert_eq!(conn.query_row("SELECT position FROM queue_items WHERE id = ?1", [id], |r| r.get::<_, i64>(0)).unwrap(), max);
    let brief = Brief { name: "", description: "d", persona: "", model: "", model_reason: "", size: "", category: "", automerge: false, automerge_reason: "", clarify: &[] };
    assert!(finish_triage(&conn, id, "s1", &brief).unwrap());
    assert_eq!(queue_item(&conn, id).unwrap().state, "queued");
    conn.execute("UPDATE queue_items SET state = 'working' WHERE id = ?1", [id]).unwrap();
    assert_eq!(move_queue_item_to_project(&conn, id, &a.id, Some("s2")), Err("This item can no longer be moved.".into()));
    assert_eq!(queue_item(&conn, id).unwrap().project_id, b.id);
}

#[test]
fn review_takes_finished_work_and_passed_checks_and_gives_them_back() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    let set = |state: &str| conn.execute("UPDATE queue_items SET state = ?2, worker_pane = '%1' WHERE id = ?1", params![id, state]).unwrap();
    let got = || queue_item(&conn, id).map(|i| (i.state, i.worker_pane)).unwrap();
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
    let set = |state: &str| conn.execute("UPDATE queue_items SET state = ?2, worker_pane = '%1', attempts = 2 WHERE id = ?1", params![id, state]).unwrap();
    let got = || queue_item(&conn, id).map(|i| (i.state, i.worker_pane, i.error)).unwrap();
    set("checks");
    assert_eq!(leave_checks_by_hand(&conn, id, "work_failed"), Ok(true));
    assert_eq!(got(), ("work_failed".into(), None, Some("Marked failed while its checks ran.".into())));
    set("checks");
    assert_eq!(leave_checks_by_hand(&conn, id, "queued"), Ok(true));
    assert_eq!(got(), ("queued".into(), None, None));
    assert_eq!(conn.query_row("SELECT attempts FROM queue_items WHERE id = ?1", [id], |r| r.get::<_, i64>(0)).unwrap(), 0);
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
    assert_eq!((item.state.as_str(), item.triager_session_id), ("proposed", None));
    confirm_proposed(&conn, id, "s1").unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.state.as_str(), item.triager_session_id.as_deref()), ("triaging", Some("s1")));
    // Already triaging: refused, and the triager's session is kept.
    assert!(confirm_proposed(&conn, id, "s2").is_err());
    assert_eq!(queue_item(&conn, id).unwrap().triager_session_id.as_deref(), Some("s1"));
}

#[test]
fn pending_messages_come_back_oldest_first_until_removed() {
    let conn = open(":memory:").unwrap();
    assert_eq!(pending_messages(&conn).unwrap(), []);
    let first = add_pending_message(&conn, 7, "check the logs", false).unwrap();
    let second = add_pending_message(&conn, 3, "and again", true).unwrap();
    let message = |id, item_id, text: &str, harness| PendingMessage { id, item_id, text: text.into(), harness };
    assert_eq!(pending_messages(&conn).unwrap(), [message(first, 7, "check the logs", false), message(second, 3, "and again", true)]);
    remove_pending_message(&conn, first).unwrap();
    assert_eq!(pending_messages(&conn).unwrap(), [message(second, 3, "and again", true)]);
}

#[test]
fn pending_messages_report_a_database_without_their_table() {
    let conn = Connection::open_in_memory().unwrap();
    assert!(add_pending_message(&conn, 1, "hi", false).unwrap_err().contains("pending_messages"));
    assert!(pending_messages(&conn).unwrap_err().contains("pending_messages"));
    assert!(remove_pending_message(&conn, 1).unwrap_err().contains("pending_messages"));
}

#[test]
fn only_a_conversation_pane_names_a_project() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let talk = add_conversation(&conn, &p.id, "hi", &[], "").unwrap();
    set_talking(&conn, talk.id, "%7", "sess", "fable").unwrap();
    assert_eq!(talking_conversation(&conn, "%7").unwrap(), Some((p.id.clone(), Some("fable".into()), "hi".into())));
    assert_eq!(talking_conversation(&conn, "%8").unwrap(), None);
    assert_eq!(cleanup_caller(&conn, "%7").unwrap(), Some((p.id, Some("fable".into()), "hi".into())));
}

#[test]
fn a_json_conversation_keeps_its_agent_folder_through_a_terminal_and_back() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let talk = add_conversation(&conn, &p.id, "hi", &[], "").unwrap();
    set_talking(&conn, talk.id, "json:queue-talk-1-fable", "sess", "fable").unwrap();
    let kind = |c: &Connection| queue_item(c, talk.id).map(|i| (i.worker_pane, i.agent_kind, i.agent_folder)).unwrap();
    let some = |s: &str| Some(s.to_string());
    assert_eq!(kind(&conn), (some("json:queue-talk-1-fable"), some("json"), some("queue-talk-1-fable")));
    assert_eq!(talking_conversation(&conn, "json:queue-talk-1-fable").unwrap().map(|t| t.2), some("hi"));
    assert!(set_agent_pane(&conn, talk.id, "%4", "terminal").unwrap());
    assert_eq!(kind(&conn), (some("%4"), some("terminal"), some("queue-talk-1-fable")));
    assert!(set_agent_pane(&conn, talk.id, "json:queue-talk-1-fable", "json").unwrap());
    assert_eq!(kind(&conn), (some("json:queue-talk-1-fable"), some("json"), some("queue-talk-1-fable")));
}

#[test]
fn a_tmux_worker_is_a_terminal_agent_and_stopping_clears_it() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "Fix it").unwrap();
    conn.execute("UPDATE queue_items SET state = 'queued' WHERE id = ?1", [id]).unwrap();
    assert!(start_work(&conn, id, "%3", "sess", "b", "/w").unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.agent_kind.as_deref(), item.agent_folder), (Some("terminal"), None));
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
    let set = |state: &str| conn.execute("UPDATE queue_items SET state = ?1, worker_pane = '%9', model = 'fable' WHERE id = ?2", params![state, id]).unwrap();
    set("working");
    assert_eq!(cleanup_caller(&conn, "%9").unwrap(), Some((p.id, Some("fable".into()), "Survey".into())));
    assert_eq!(talking_conversation(&conn, "%9").unwrap(), None);
    for state in ["triaging", "done"] {
        set(state);
        assert_eq!(cleanup_caller(&conn, "%9").unwrap(), None, "{state}");
    }
}

#[test]
fn a_brief_with_questions_waits_in_clarify_until_answered() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "Vague").unwrap();
    confirm_proposed(&conn, id, "s0").unwrap();
    let choice = |label: &str| crate::sessions::Choice { label: label.into(), description: String::new() };
    let questions = [crate::sessions::Ask { question: "Which list?".into(), header: "List".into(), options: vec![choice("Archive"), choice("Queue")], multi_select: false }];
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", clarify: &questions };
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
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", clarify: &questions };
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
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", clarify: &[] };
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
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: true, automerge_reason: "A pure function with tests.", clarify: &[] };
    assert!(finish_triage(&conn, id, "s1", &brief).unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.automerge, item.automerge_reason.as_deref()), (true, Some("A pure function with tests.")));
    // A rewrite can take the flag away, and an empty reason is saved as none.
    start_triage(&conn, id, "s2", Some("Touch the UI too")).unwrap();
    assert!(finish_triage(&conn, id, "s2", &Brief { automerge: false, automerge_reason: "", ..brief }).unwrap());
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.automerge, item.automerge_reason), (false, None));
}

#[test]
fn a_requested_change_goes_to_the_triager_and_its_new_brief_goes_to_the_bottom() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "", size: "small", category: "feature", automerge: false, automerge_reason: "", clarify: &[] };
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

// Archives items with these titles in order, so the last is the newest, and gives their ids.
fn archive_titled(conn: &Connection, project: &str, titles: &[&str]) -> Vec<i64> {
    titles
        .iter()
        .enumerate()
        .map(|(n, t)| {
            let id = add_queue_item(conn, project, t, &[], "s", false).unwrap().id;
            archive_queue_item(conn, id, false).unwrap();
            conn.execute("UPDATE queue_items SET archived_at = ?2 WHERE id = ?1", params![id, format!("2026-01-01 00:00:{n:02}")]).unwrap();
            id
        })
        .collect()
}

fn page_ids(conn: &Connection, project: &str, page: &ArchivePage) -> Vec<i64> {
    archived_queue_items(conn, project, false, page).unwrap().iter().map(|a| a.item.id).collect()
}

#[test]
fn an_archive_page_gives_the_next_items_newest_first() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ids = archive_titled(&conn, &p.id, &["a", "b", "c", "d", "e"]);
    let page = |offset, limit| page_ids(&conn, &p.id, &ArchivePage { offset, limit, search: None, until_id: None });
    assert_eq!(page(0, 2), [ids[4], ids[3]]);
    assert_eq!(page(2, 2), [ids[2], ids[1]]);
    assert_eq!(page(4, 2), [ids[0]]);
    assert!(page(5, 2).is_empty());
    // Down to a linked item past the first page, and no further; a page already past it is unchanged.
    let until = |offset, id| page_ids(&conn, &p.id, &ArchivePage { offset, limit: 2, search: None, until_id: Some(id) });
    assert_eq!(until(0, ids[1]), [ids[4], ids[3], ids[2], ids[1]]);
    assert_eq!(until(0, ids[4]), [ids[4], ids[3]]);
    assert_eq!(until(2, ids[4]), [ids[2], ids[1]]);
}

#[test]
fn the_archive_search_matches_titles_containing_the_text_ignoring_case() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ids = archive_titled(&conn, &p.id, &["Fix login", "Add 100% coverage", "Add 1000 coverage", "Rename x_y", "Rename xay", "Ünïcode TITLE\nfix in body"]);
    conn.execute("UPDATE queue_items SET description = 'Named fix' WHERE id = ?1", [ids[2]]).unwrap();
    let search = |s: &str| page_ids(&conn, &p.id, &ArchivePage { offset: 0, limit: 100, search: Some(s), until_id: None });
    assert_eq!(search("fix"), [ids[2], ids[0]]);
    assert_eq!(search("FIX LOGIN"), [ids[0]]);
    assert_eq!(search("0%"), [ids[1]]);
    assert_eq!(search("x_y"), [ids[3]]);
    assert_eq!(search("ünïcode title"), [ids[5]]);
    assert_eq!(search("").len(), 6);
    assert_eq!(page_ids(&conn, &p.id, &ArchivePage { offset: 1, limit: 1, search: Some("rename"), until_id: None }), [ids[3]]);
}

#[test]
fn an_archived_item_leaves_the_queue_keeps_its_row_and_its_state() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    set_setting(&conn, &production_key(&p.id), "1").unwrap();
    let a = add_queue_item(&conn, &p.id, "a", &[], "s", false).unwrap().id;
    let b = add_queue_item(&conn, &p.id, "b", &[], "s", false).unwrap().id;
    archive_queue_item(&conn, a, false).unwrap();
    archive_queue_item(&conn, b, true).unwrap();
    assert!(queue_items(&conn, &p.id).unwrap().is_empty() && all_queue_items(&conn).unwrap().is_empty());
    assert!(queue_item(&conn, a).is_err());
    let kept = archived_queue_items(&conn, &p.id, false, &ArchivePage::ALL).unwrap();
    assert_eq!(kept.iter().map(|a| (a.item.id, a.item.deleted, a.item.mode.as_deref())).collect::<Vec<_>>(), [(a, false, Some("production"))]);
    assert_eq!(archived_queue_items(&conn, &p.id, true, &ArchivePage::ALL).unwrap().len(), 2);
    // An archived row's state stays as it ended, and a new item never takes its number.
    fail_all_triage(&conn).unwrap();
    conn.execute("UPDATE queue_items SET state = 'queued' WHERE id = ?1", [a]).unwrap();
    assert_eq!(conn.query_row("SELECT state FROM queue_items WHERE id = ?1", [a], |r| r.get::<_, String>(0)).unwrap(), "triaging");
    assert!(add_queue_item(&conn, &p.id, "c", &[], "s", false).unwrap().id > b);
}


#[test]
fn times_add_up_spans_between_events() {
    let e = |kind: &str, at: f64| Event { kind: kind.into(), detail: None, at, started: None, finished: None };
    let run = |at: f64, started: f64, finished: f64, passed: bool| Event {
        kind: "checks_run".into(),
        detail: Some(format!(r#"{{"head":"h","passed":{passed}}}"#)),
        at,
        started: Some(started),
        finished: Some(finished),
    };
    let action = |what: &str, at: f64| Event { kind: "action".into(), detail: Some(what.into()), ..e("", at) };
    let events = [
        e("created", 0.0),
        e("triaging", 0.0),
        e("queued", 10.0),
        e("working", 30.0),
        e("asked", 40.0),
        action("answer", 45.0),
        e("answered", 45.0),
        e("queued", 50.0), // the worker died; a second attempt
        e("working", 60.0),
        e("checks", 100.0),
        e("conflict", 110.0),
        run(120.0, 100.0, 115.0, false),
        e("conflict_cleared", 125.0),
        run(160.0, 130.0, 150.0, true),
        e("archived", 160.0),
        action("merge", 170.0),
    ];
    let t = times(&events, 1000.0);
    assert_eq!((t.total, t.queued, t.working, t.waiting, t.conflict), (160.0, 30.0, 60.0, 5.0, 15.0));
    assert_eq!((t.questions, t.checks, t.checks_runs, t.checks_failed, t.fixing), (vec![5.0], 35.0, 2, 1, 15.0));
    assert_eq!(t.touches.into_iter().collect::<Vec<_>>(), [("answer".to_string(), 1), ("merge".to_string(), 1)]);
    // Still live: spans run to now, and an open question counts as waiting.
    let t = times(&[e("created", 0.0), e("working", 0.0), e("asked", 5.0)], 20.0);
    assert_eq!((t.total, t.working, t.waiting), (20.0, 20.0, 15.0));
}

#[test]
fn state_changes_and_archiving_are_recorded_as_events() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "a", &[], "s", false).unwrap().id;
    fail_all_triage(&conn).unwrap();
    archive_queue_item(&conn, id, true).unwrap();
    let kinds: Vec<String> = conn.prepare("SELECT kind FROM queue_events WHERE item_id = ?1 ORDER BY rowid").unwrap().query_map([id], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert_eq!(kinds, ["created", "triaging", "failed", "archived"]);
    assert_eq!(archived_queue_items(&conn, &p.id, true, &ArchivePage::ALL).unwrap()[0].times.touches.len(), 0);
}

#[test]
fn usage_saved_twice_for_a_session_keeps_one_row_and_counts_tools_by_filter() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "a", &[], "s", false).unwrap().id;
    let mut u = crate::sessions::Usage { model: Some("m".into()), tokens: [1, 2, 3, 4], agent_secs: 5.0, tools: [(("Bash".into(), "git".into()), 2)].into() };
    save_usage(&conn, id, "worker", "s1", &u).unwrap();
    u.tools.insert(("Read".into(), String::new()), 1);
    save_usage(&conn, id, "worker", "s1", &u).unwrap();
    save_usage(&conn, id, "worker", "s2", &u).unwrap();
    archive_queue_item(&conn, id, false).unwrap();
    let a = &archived_queue_items(&conn, &p.id, false, &ArchivePage::ALL).unwrap()[0].usage;
    assert_eq!((a.input, a.cache_write, a.agent_secs, a.sessions, a.models.clone()), (2, 8, 10.0, 2, vec!["m".to_string()]));
    let git = ToolCount { tool: "Bash".into(), program: "git".into(), calls: 4, items: 1 };
    assert_eq!(tool_counts(&conn, &p.id, Some("prototype"), Some("m"), None, None).unwrap()[0], git);
    assert_eq!(tool_counts(&conn, &p.id, None, Some("other"), None, None).unwrap(), []);
    assert_eq!(tool_counts(&conn, &p.id, None, None, None, Some("2000-01-01")).unwrap(), []);
}

#[test]
fn metrics_add_up_two_archived_items_and_narrow_by_filter() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let a = add_queue_item(&conn, &p.id, "a", &[], "s", false).unwrap().id;
    let b = add_queue_item(&conn, &p.id, "b", &[], "s", false).unwrap().id;
    let gone = add_queue_item(&conn, &p.id, "c", &[], "s", false).unwrap().id;
    set_spawn(&conn, b, a, "proposed").unwrap();
    let usage = |model: &str, agent_secs: f64| crate::sessions::Usage {
        model: Some(model.into()),
        tokens: [1, 2, 3, 4],
        agent_secs,
        tools: [(("Bash".into(), "git".into()), 2)].into(),
    };
    save_usage(&conn, a, "worker", "s1", &usage("m1", 10.0)).unwrap();
    save_usage(&conn, b, "worker", "s2", &usage("m2", 30.0)).unwrap();
    add_event(&conn, a, "action", Some("answer")).unwrap();
    for (id, deleted) in [(a, false), (b, false), (gone, true)] {
        archive_queue_item(&conn, id, deleted).unwrap();
    }
    let all = project_metrics(&conn, &p.id, &MetricFilters::default()).unwrap();
    assert_eq!((all.items, all.finished, all.discarded, all.conversations), (2, 2, 1, 0));
    assert_eq!(all.times["agent"] / all.items as f64, 20.0);
    assert_eq!(all.tools, [ToolCount { tool: "Bash".into(), program: "git".into(), calls: 4, items: 2 }]);
    assert_eq!(all.tokens.iter().map(|t| (t.model.as_str(), t.output)).collect::<Vec<_>>(), [("m1", 2), ("m2", 2)]);
    assert_eq!((all.touches[0].count, all.spawned["before_pr"], all.models.len()), (1, 1, 2));
    let m2 = MetricFilters { model: Some("m2".into()), ..Default::default() };
    let one = project_metrics(&conn, &p.id, &m2).unwrap();
    assert_eq!((one.items, one.discarded, one.times["agent"], one.tools[0].calls), (1, 0, 30.0, 2));
    let ids = |figure: &str| metric_items(&conn, &p.id, &MetricFilters::default(), figure).unwrap().iter().map(|a| a.item.id).collect::<Vec<_>>();
    assert_eq!((ids("discarded"), ids("touch:answer"), ids("spawned:before_pr")), (vec![gone], vec![a], vec![b]));
    assert_eq!(ids("tool:Bash:git").len(), 2);
    assert_eq!(ids("time:agent").len(), 2);
}

#[test]
fn daily_figures_count_finished_items_by_archive_day_with_gaps_as_zeros() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ids: Vec<i64> = (0..3).map(|i| add_queue_item(&conn, &p.id, &i.to_string(), &[], "s", false).unwrap().id).collect();
    for &id in &ids {
        archive_queue_item(&conn, id, false).unwrap();
    }
    for (id, day) in ids.iter().zip(["2026-01-01T10:00:00.000Z", "2026-01-01T23:00:00.000Z", "2026-01-03T01:00:00.000Z"]) {
        conn.execute("UPDATE queue_items SET archived_at = ?2 WHERE id = ?1", params![id, day]).unwrap();
    }
    conn.execute(
        "INSERT INTO queue_events VALUES (?1, '2026-01-01T10:00:00.000Z', 'checks_run', '{\"head\":\"h\",\"passed\":true,\"started\":\"2026-01-01T09:00:00Z\",\"finished\":\"2026-01-01T09:01:00Z\"}')",
        [ids[0]],
    )
    .unwrap();
    let daily = project_metrics(&conn, &p.id, &MetricFilters::default()).unwrap().daily;
    let days: Vec<(String, i64)> = daily.iter().map(|d| (d.day.clone(), d.finished)).collect();
    assert_eq!(days, [("2026-01-01".into(), 2), ("2026-01-02".into(), 0), ("2026-01-03".into(), 1)]);
    // 60 s of checks across the two items finished on the first day.
    assert_eq!(daily.iter().map(|d| d.checks).collect::<Vec<_>>(), [30.0, 0.0, 0.0]);
    assert_eq!(metric_items(&conn, &p.id, &MetricFilters::default(), "day:2026-01-01").unwrap().len(), 2);
    let to = MetricFilters { to: Some("2026-01-02".into()), ..Default::default() };
    assert_eq!(project_metrics(&conn, &p.id, &to).unwrap().daily.len(), 1);
}

#[test]
fn a_groups_first_archived_item_carries_the_groups_lines() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let root = add_queue_item(&conn, &p.id, "a", &[], "s", false).unwrap().id;
    let child = add_queue_item(&conn, &p.id, "b", &[], "s", false).unwrap().id;
    let lone = add_queue_item(&conn, &p.id, "c", &[], "s", false).unwrap().id;
    set_spawn(&conn, child, root, "proposed").unwrap();
    let u = crate::sessions::Usage { model: Some("m".into()), tokens: [1, 2, 3, 4], agent_secs: 5.0, tools: Default::default() };
    save_usage(&conn, root, "worker", "s1", &u).unwrap();
    save_usage(&conn, child, "worker", "s2", &u).unwrap();
    for id in [root, child, lone] {
        archive_queue_item(&conn, id, false).unwrap();
    }
    let list = archived_queue_items(&conn, &p.id, false, &ArchivePage::ALL).unwrap();
    let get = |id| list.iter().find(|a| a.item.id == id).unwrap();
    assert_eq!(get(root).usage_line, "m · agent 5 s over 1 session · tokens in 1, out 2, cache read 3, cache write 4");
    assert_eq!(get(root).group_usage_line.as_deref(), Some("m · agent 10 s over 2 sessions · tokens in 2, out 4, cache read 6, cache write 8"));
    assert!(get(root).group_times_line.as_deref().is_some_and(|l| l.starts_with("total ")));
    assert_eq!((get(child).group_times_line.clone(), get(lone).group_usage_line.clone()), (None, None));
    assert_eq!(get(lone).usage_line, "");
}

#[test]
fn spawned_items_join_their_parents_group() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let root = add_queue_item(&conn, &p.id, "a", &[], "s", false).unwrap().id;
    let early = add_queue_item(&conn, &p.id, "b", &[], "s", false).unwrap().id;
    set_spawn(&conn, early, root, "proposed").unwrap();
    conn.execute("UPDATE queue_items SET pr_number = 7, pr_folder = '/f' WHERE id = ?1", [root]).unwrap();
    let n = |number| NewFinishing { project: &p.id, position: 0, kind: "checks", text: "t", description: "t", model: "m", branch: None, worktree: None, number, folder: "/f", triager: None, merged: None };
    let late = add_finishing_item(&conn, &n(7)).unwrap();
    let orphan = add_finishing_item(&conn, &n(8)).unwrap();
    let get = |id| conn.query_row("SELECT group_id, parent_id, spawn_type, spawn_kind FROM queue_items WHERE id = ?1", [id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?))).unwrap();
    assert_eq!(get(root), (root, None, None, None));
    assert_eq!(get(early), (root, Some(root), Some("before_pr".into()), Some("proposed".into())));
    assert_eq!(get(late), (root, Some(root), Some("follow_up".into()), Some("checks".into())));
    assert_eq!(get(orphan), (orphan, None, None, None));
    assert_eq!(spawn_counts(&conn, &p.id).unwrap(), [(root, "before_pr".into(), 1), (root, "follow_up".into(), 1)]);
}

#[test]
fn deklonk_of_finds_the_tickets_deklonk_item_even_after_it_has_its_own_pull_request() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ticket = add_queue_item(&conn, &p.id, "a", &[], "s", false).unwrap().id;
    conn.execute("UPDATE queue_items SET pr_number = 7, pr_folder = '/f' WHERE id = ?1", [ticket]).unwrap();
    assert_eq!(deklonk_of(&conn, ticket).unwrap(), None);
    let n = NewFinishing { project: &p.id, position: 0, kind: "deklonk", text: "t", description: "t", model: "m", branch: Some("b"), worktree: None, number: 7, folder: "/f", triager: None, merged: None };
    let d = add_finishing_item(&conn, &n).unwrap();
    conn.execute("UPDATE queue_items SET pr_number = 8 WHERE id = ?1", [d]).unwrap();
    assert_eq!((deklonk_of(&conn, ticket).unwrap(), deklonk_of(&conn, d).unwrap()), (Some(d), None));
    archive_queue_item(&conn, d, false).unwrap();
    assert_eq!(deklonk_of(&conn, ticket).unwrap(), Some(d));
}

#[test]
fn a_conflict_item_keeps_its_title_and_gets_its_description_updated_until_it_starts() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let n = NewFinishing { project: &p.id, position: 0, kind: "conflict", text: "Resolve conflicts", description: "Pull request #1: A", model: "m", branch: Some("b"), worktree: None, number: 1, folder: "/f", triager: None, merged: None };
    let id = add_finishing_item(&conn, &n).unwrap();
    let item = read_item(&conn, id).unwrap();
    assert_eq!((item.text.as_str(), item.description.as_deref()), ("Resolve conflicts", Some("Pull request #1: A")));
    assert!(update_merged_item(&conn, id, "Resolve conflicts", "Pull requests #1, #2: A; B", &[]).unwrap());
    let item = read_item(&conn, id).unwrap();
    assert_eq!((item.text.as_str(), item.description.as_deref()), ("Resolve conflicts", Some("Pull requests #1, #2: A; B")));
    conn.execute("UPDATE queue_items SET state = 'working' WHERE id = ?1", [id]).unwrap();
    assert!(!update_merged_item(&conn, id, "x", "y", &[]).unwrap());
}

/// Reads item `id` through `to_queue_item`, archived or not.
fn read_item(conn: &Connection, id: i64) -> rusqlite::Result<QueueItem> {
    conn.query_row(&format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE id = ?1"), [id], to_queue_item)
}

#[test]
fn a_queue_row_maps_every_column_to_its_field() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap().id;
    conn.execute(
        "UPDATE queue_items SET position = 3, state = 'working', text = 'Do it', images = '[\"a.png\",\"b.png\"]', description = 'Desc',
            persona = 'Pat', model = 'opus', model_reason = 'Hard', size = 'large', overlaps = '[5]', note = 'Note',
            triager_session_id = 'tri', error = 'Err', created_at = 'c-at', updated_at = 'u-at', worker_pane = '%4',
            worker_session_id = 'ws', branch = 'br', worktree = '/wt', attempts = 2, worker_report = 'Rep', kind = 'checks',
            pr_number = 12, pr_url = 'https://pr', pr_folder = '/f', checks_head = 'abc', pr_failure = 'Fail', category = 'bug',
            added_by = 'Conv', overnight = 1,
            merged_prs = '[{\"number\":9,\"title\":\"T\",\"branch\":\"b9\",\"note\":\"main\",\"worktree\":\"/w9\"}]',
            archived_at = 'a-at', deleted = 1, mode = 'production', group_id = 7, parent_id = 6, spawn_type = 'follow_up',
            spawn_kind = 'proposed', agent_kind = 'json', agent_folder = 'af', name = 'do the thing', agent_written = 1,
            waiting = 'all 4 are in use', waiting_since = 1700,
            clarify = '[\"Which?\", {\"question\":\"How?\",\"header\":\"H\",\"options\":[{\"label\":\"A\",\"description\":\"D\"}],\"multiSelect\":true}, \" \"]',
            paused = 1, agent_number = 3, taken_tree = '/wt-2', agent_name = 'odd-yak', automerge = 1, automerge_reason = 'Tests cover it'
         WHERE id = ?1",
        [id],
    )
    .unwrap();
    let want = QueueItem {
        id,
        project_id: p.id.clone(),
        position: 3,
        state: "working".into(),
        text: "Do it".into(),
        images: vec!["a.png".into(), "b.png".into()],
        description: Some("Desc".into()),
        persona: Some("Pat".into()),
        model: Some("opus".into()),
        model_reason: Some("Hard".into()),
        size: Some("large".into()),
        overlaps: vec![],
        note: Some("Note".into()),
        triager_session_id: Some("tri".into()),
        error: Some("Err".into()),
        created_at: "c-at".into(),
        updated_at: "u-at".into(),
        worker_pane: Some("%4".into()),
        worker_session_id: Some("ws".into()),
        branch: Some("br".into()),
        worktree: Some("/wt".into()),
        attempts: 2,
        worker_report: Some("Rep".into()),
        kind: Some("checks".into()),
        pr_number: Some(12),
        pr_url: Some("https://pr".into()),
        pr_folder: Some("/f".into()),
        checks_head: Some("abc".into()),
        pr_failure: Some("Fail".into()),
        category: Some("bug".into()),
        added_by: Some("Conv".into()),
        overnight: true,
        paused: true,
        agent_number: Some(3),
        taken_tree: Some("/wt-2".into()),
        agent_name: Some("odd-yak".into()),
        no_automerge: false,
        fixed_model: None,
        automerge: true,
        automerge_reason: Some("Tests cover it".into()),
        merged_prs: vec![MergedPr { number: 9, title: "T".into(), branch: "b9".into(), note: "main".into(), into_branch: None, worktree: Some("/w9".into()), waits_for_user: false }],
        archived_at: Some("a-at".into()),
        deleted: true,
        mode: Some("production".into()),
        group_id: Some(7),
        parent_id: Some(6),
        spawn_type: Some("follow_up".into()),
        spawn_kind: Some("proposed".into()),
        agent_kind: Some("json".into()),
        agent_folder: Some("af".into()),
        name: Some("do the thing".into()),
        agent_written: true,
        waiting: Some("all 4 are in use".into()),
        waiting_since: Some(1700),
        step: None,
        starting: false,
        agent_working: false,
        agent_asking: false,
        agent_blocked: None,
        agent_asked: None,
        agent_tokens: None,
        agent_context_window: None,
        agent_previews: Vec::new(),
        deklonk: None,
        clarify: vec![
            crate::sessions::Ask { question: "Which?".into(), header: String::new(), options: vec![], multi_select: false },
            crate::sessions::Ask { question: "How?".into(), header: "H".into(), options: vec![crate::sessions::Choice { label: "A".into(), description: "D".into() }], multi_select: true },
        ],
    };
    assert_eq!(read_item(&conn, id).unwrap(), want);
}

#[test]
fn a_queue_row_with_unreadable_json_maps_to_empty_lists() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap().id;
    let lists = |i: QueueItem| (i.images, i.merged_prs, i.clarify);
    conn.execute("UPDATE queue_items SET images = 'x', merged_prs = NULL, clarify = NULL WHERE id = ?1", [id]).unwrap();
    assert_eq!(lists(read_item(&conn, id).unwrap()), (vec![], vec![], vec![]));
    conn.execute("UPDATE queue_items SET merged_prs = 'x', clarify = 'x' WHERE id = ?1", [id]).unwrap();
    assert_eq!(lists(read_item(&conn, id).unwrap()), (vec![], vec![], vec![]));
    let fresh = read_item(&conn, id).unwrap();
    assert_eq!((fresh.description, fresh.pr_number, fresh.overnight, fresh.paused, fresh.deleted, fresh.agent_written), (None, None, false, false, false, false));
}

#[test]
fn a_queue_row_with_a_column_of_the_wrong_type_is_an_error() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap().id;
    let columns: Vec<&str> = QUEUE_COLUMNS.split(", ").collect();
    for n in 0..columns.len() {
        let mut cols = columns.clone();
        cols[n] = "X'00'";
        let got = conn.query_row(&format!("SELECT {} FROM queue_items WHERE id = ?1", cols.join(", ")), [id], to_queue_item);
        // `overlaps` (column 11) is worked out when the list is read, so its column is never read.
        match got {
            Err(rusqlite::Error::InvalidColumnType(i, ..)) => assert_eq!(i, n, "{}", columns[n]),
            other => assert!(n == 11 && other.is_ok(), "{}: {other:?}", columns[n]),
        }
    }
}

#[test]
fn a_new_project_has_no_links_and_follows_the_app_wide_switches() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let got = rename_project(&conn, &p.id, "q").unwrap();
    let want = Project { name: "q".into(), updated_at: got.updated_at.clone(), automatic: true, ..p };
    assert_eq!(got, want);
    assert_eq!((got.session_ids.len(), got.project_contexts.len(), got.files.len(), got.cloud_sessions.len()), (0, 0, 0, 0));
    assert_eq!((got.account, got.production, got.dependabot_prs, got.dependabot_overrides.len(), got.queue), (None, false, true, 0, 0));
}

#[test]
fn a_project_reads_its_links_in_order_and_its_settings() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let other = create_project(&conn, "o").unwrap();
    for s in ["s2", "s1"] {
        set_project_session(&conn, &p.id, s, true).unwrap();
    }
    set_project_session(&conn, &other.id, "s9", true).unwrap();
    for c in ["/b", "/a"] {
        add_project_context(&conn, &p.id, c).unwrap();
    }
    conn.execute("UPDATE project_contexts SET tmux_session = 'old' WHERE path = '/a'", []).unwrap();
    for f in ["/z.md", "/y.md"] {
        add_file(&conn, &p.id, f).unwrap();
    }
    add_cloud_session(&conn, &p.id, "/c2", "t2").unwrap();
    add_cloud_session(&conn, &p.id, "/c1", "t1").unwrap();
    set_setting(&conn, &account_key(&p.id), "work").unwrap();
    set_setting(&conn, &production_key(&p.id), "1").unwrap();
    set_setting(&conn, &dependabot_prs_key(&p.id), "0").unwrap();
    set_setting(&conn, &dependabot_overrides_key(&p.id), "{\"/a\":true,\"/b\":false}").unwrap();
    for t in ["one", "two", "three"] {
        add_queue_item(&conn, &p.id, t, &[], "s", false).unwrap();
    }
    let gone = add_queue_item(&conn, &p.id, "gone", &[], "s", false).unwrap().id;
    archive_queue_item(&conn, gone, true).unwrap();
    add_conversation(&conn, &p.id, "hi", &[], "").unwrap();
    add_queue_item(&conn, &other.id, "elsewhere", &[], "s", false).unwrap();
    let got = set_project_session(&conn, &p.id, "s3", false).unwrap();
    let folder = |path: &str, tmux: Option<&str>| Folder { path: path.into(), tmux_session: tmux.map(Into::into) };
    assert_eq!(got.session_ids, ["s2", "s1"]);
    assert_eq!(got.project_contexts, [folder("/b", None), folder("/a", Some("old"))]);
    assert_eq!(got.files, ["/z.md", "/y.md"]);
    assert_eq!(got.cloud_sessions, [folder("/c2", Some("t2")), folder("/c1", Some("t1"))]);
    assert_eq!((got.account.as_deref(), got.account_kind, got.production, got.dependabot_prs, got.queue), (Some("work"), crate::accounts::Kind::Claude, true, false, 3));
    assert_eq!(got.dependabot_overrides, HashMap::from([("/a".to_string(), true), ("/b".to_string(), false)]));
}

#[test]
fn a_project_on_a_deepseek_account_says_so() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    set_setting(&conn, "claude_account_kinds", r#"{"ds":"deepseek"}"#).unwrap();
    set_setting(&conn, &account_key(&p.id), "ds").unwrap();
    assert_eq!(archive_project(&conn, &p.id).unwrap().account_kind, crate::accounts::Kind::DeepSeek);
}

#[test]
fn a_project_reads_an_empty_account_or_unreadable_overrides_as_none() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    set_setting(&conn, &account_key(&p.id), "").unwrap();
    set_setting(&conn, &production_key(&p.id), "yes").unwrap();
    set_setting(&conn, &dependabot_prs_key(&p.id), "1").unwrap();
    set_setting(&conn, &dependabot_overrides_key(&p.id), "x").unwrap();
    let got = archive_project(&conn, &p.id).unwrap();
    assert_eq!((got.account, got.production, got.dependabot_prs, got.dependabot_overrides.len()), (None, false, true, 0));
}

#[test]
fn a_projects_own_automatic_switch_overrides_the_app_wide_one() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let automatic = |app: Option<&str>, own: Option<&str>| {
        for (key, value) in [(AUTOMATIC.to_string(), app), (automatic_key(&p.id), own)] {
            match value {
                Some(v) => set_setting(&conn, &key, v).unwrap(),
                None => drop(conn.execute("DELETE FROM settings WHERE key = ?1", [key]).unwrap()),
            }
        }
        unarchive_project(&conn, &p.id).unwrap().automatic
    };
    assert!(automatic(None, None));
    assert!(automatic(Some("true"), None));
    assert!(!automatic(Some("false"), None));
    assert!(automatic(Some("false"), Some("1")));
    assert!(!automatic(None, Some("0")));
    assert!(!automatic(None, Some("true")));
}

#[test]
fn metric_items_lists_the_items_behind_each_figure() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let new = |t: &str| add_queue_item(&conn, &p.id, t, &[], "s", false).unwrap().id;
    let (a, b, gone) = (new("a"), new("b"), new("c"));
    let talk = add_conversation(&conn, &p.id, "hi", &[], "").unwrap().id;
    set_spawn(&conn, b, a, "proposed").unwrap();
    let usage = |model: Option<&str>| crate::sessions::Usage { model: model.map(Into::into), tokens: [1, 2, 3, 4], agent_secs: 5.0, tools: [(("Bash".into(), "git".into()), 1)].into() };
    save_usage(&conn, a, "worker", "s1", &usage(Some("m1"))).unwrap();
    save_usage(&conn, talk, "worker", "s2", &usage(None)).unwrap();
    add_event(&conn, b, "action", None).unwrap();
    add_event(&conn, a, "action", Some("merge")).unwrap();
    for (id, deleted) in [(a, false), (b, false), (gone, true), (talk, false)] {
        archive_queue_item(&conn, id, deleted).unwrap();
    }
    conn.execute("UPDATE queue_items SET archived_at = '2026-01-02T00:00:00.000Z' WHERE id = ?1", [b]).unwrap();
    conn.execute("UPDATE queue_items SET archived_at = '2026-01-01T00:00:00.000Z' WHERE id IN (?1, ?2, ?3)", [a, gone, talk]).unwrap();
    let all = MetricFilters::default();
    let ids = |f: &MetricFilters, figure: &str| metric_items(&conn, &p.id, f, figure).map(|l| l.iter().map(|a| a.item.id).collect::<Vec<_>>());
    let cases: [(&str, Vec<i64>); 14] = [
        ("finished", vec![b, a]),
        ("discarded", vec![gone]),
        ("conversations", vec![talk]),
        ("touch:merge", vec![a]),
        ("touch:", vec![b]),
        ("model:m1", vec![a]),
        ("model:", vec![talk]),
        ("tool:Bash:git", vec![talk, a]),
        ("tool:Bash", vec![]),
        ("spawned:before_pr", vec![b]),
        ("time:agent", vec![talk, a]),
        ("time:checks", vec![]),
        ("day:2026-01-01", vec![a]),
        ("day:2026-01-02", vec![b]),
    ];
    for (figure, want) in cases {
        assert_eq!(ids(&all, figure), Ok(want), "{figure}");
    }
    let m1 = MetricFilters { model: Some("m1".into()), ..Default::default() };
    assert_eq!(ids(&m1, "tool:Bash:git"), Ok(vec![a]));
    assert_eq!(ids(&m1, "finished"), Ok(vec![a]));
    assert_eq!(ids(&all, "nope:x"), Err("No such figure: nope:x".into()));
    // Without a colon the figure's argument is empty.
    assert_eq!(ids(&all, "touch"), Ok(vec![b]));
    assert_eq!(ids(&all, "time"), Ok(vec![]));
}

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
    assert_eq!(queue_item(&conn, b).unwrap().agent_name.as_deref(), Some("achy-ant"));
    // An archived task's name stays taken.
    archive_queue_item(&conn, a, true).unwrap();
    let c = add_proposed_queue_item(&conn, &p.id, "Three").unwrap();
    assert_eq!(name_agent(&conn, c, 0).unwrap(), "achy-ape");
    set_agent_session(&conn, "achy-ant", "s-1").unwrap();
    let row: (i64, String) = conn.query_row("SELECT task_id, session_id FROM agent_names WHERE name = 'achy-ant'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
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
    assert_eq!((item.worktree, item.taken_tree.as_deref()), (None, Some("/wt-1-odd-yak")));
    // Once the worker has a tree again, nothing of its is taken.
    set_worktree(&conn, id, Some("/wt-3-odd-yak")).unwrap();
    forget_taken_tree(&conn, id).unwrap();
    let item = queue_item(&conn, id).unwrap();
    assert_eq!((item.worktree.as_deref(), item.taken_tree), (Some("/wt-3-odd-yak"), None));
}

/// A database brought up to just before the migration containing `marker`.
fn migrated_until(marker: &str) -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    let before = MIGRATIONS.iter().position(|sql| sql.contains(marker)).unwrap();
    for sql in &MIGRATIONS[..before] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", before as i64).unwrap();
    conn
}

#[test]
fn the_one_chat_there_was_becomes_chat_1_with_its_votes_and_without_its_delivery_lines() {
    let mut conn = migrated_until("CREATE TABLE chats (");
    conn.execute_batch(
        "INSERT INTO invites (login, name, added_at) VALUES ('dan', 'Dan', '09:00');
         INSERT INTO chat_deliveries (id, kind, key, name, by_name, entries, last_time, text, at)
             VALUES (4, 'log', 's1', 'Queue jump', 'Will', 3, '10:48', 'log', '10:49');
         INSERT INTO chat_messages (id, author, name, text, at, kind, delivery_id) VALUES
             (1, 'owner', 'Will', '', '10:49', 'delivery', 4),
             (2, 'dan', 'Dan', 'hello', '10:50', 'message', NULL),
             (3, 'owner', 'Will', '', '10:51', 'withdrawn', 4);
         INSERT INTO chat_votes (id, message_id, question, choices, started_by, name, owner_name, ends_at)
             VALUES (5, 2, 'hello', '[\"Yes\",\"No\"]', 'dan', 'Dan', 'Will', '2999-01-01T00:00:00.000Z');",
    )
    .unwrap();
    migrate(&mut conn).unwrap();
    let chats = shared::chats(&conn).unwrap();
    assert_eq!(chats.iter().map(|c| (c.id, c.title.as_str())).collect::<Vec<_>>(), [(1, "Chat")]);
    assert!(chats[0].projects.is_empty());
    assert_eq!(shared::invites(&conn, 1).unwrap().iter().map(|i| i.login.as_str()).collect::<Vec<_>>(), ["dan"]);
    assert_eq!(shared::chat(&conn, 1).unwrap().iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["hello"]);
    let tables: i64 = conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE name = 'chat_deliveries'", [], |r| r.get(0)).unwrap();
    assert_eq!(tables, 0);
    assert_eq!(shared::open_votes(&conn, 1).unwrap().iter().map(|v| v.id).collect::<Vec<_>>(), [5]);
}

#[test]
fn an_empty_chat_from_before_is_not_kept() {
    let mut conn = migrated_until("CREATE TABLE chats (");
    migrate(&mut conn).unwrap();
    assert!(shared::chats(&conn).unwrap().is_empty());
}

#[test]
fn a_deleted_projects_queue_items_stay_archived_as_discarded() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    delete_project(&conn, &p.id).unwrap();
    let projects: i64 = conn.query_row("SELECT COUNT(*) FROM projects WHERE id = ?1", [&p.id], |r| r.get(0)).unwrap();
    assert_eq!(projects, 0);
    let item = archived_item(&conn, id).unwrap();
    assert_eq!((item.project_id.as_str(), item.deleted), (p.id.as_str(), true));
}

/// Every column of queue item `id`, in the table's order.
fn stored_row(conn: &Connection, id: i64) -> Vec<rusqlite::types::Value> {
    conn.query_row("SELECT * FROM queue_items WHERE id = ?1", [id], |r| (0..r.as_ref().column_count()).map(|i| r.get(i)).collect())
        .unwrap()
}

#[test]
fn queue_items_lose_their_foreign_key_and_keep_their_rows_and_triggers() {
    let mut conn = migrated_until("CREATE TABLE queue_items_new");
    let p = create_project(&conn, "p").unwrap();
    let id = add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    conn.execute("UPDATE queue_items SET agent_name = 'odd-yak', paused = 1 WHERE id = ?1", [id]).unwrap();
    // The row as stored, since later migrations add columns `read_item` already reads: they must follow these unchanged.
    let before = stored_row(&conn, id);
    migrate(&mut conn).unwrap();
    assert_eq!(stored_row(&conn, id)[..before.len()], before);
    let sql: String = conn.query_row("SELECT sql FROM sqlite_master WHERE name = 'queue_items'", [], |r| r.get(0)).unwrap();
    assert!(!sql.contains("REFERENCES"));
    let triggers: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'queue_items' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(triggers, ["queue_events_archived", "queue_events_created", "queue_events_state", "queue_items_archived", "queue_items_group"]);
}

#[test]
fn a_harness_item_waits_for_a_triager_keeps_its_model_and_waits_for_the_user() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let fixed = add_harness_item(&conn, &p.id, "Review security", Some("fable")).unwrap();
    let free = add_harness_item(&conn, &p.id, "Deklonk", None).unwrap();
    let item = queue_item(&conn, fixed).unwrap();
    assert_eq!((item.state.as_str(), item.triager_session_id, item.agent_written, item.no_automerge), ("triaging", None, true, true));
    assert_eq!((item.fixed_model.as_deref(), item.added_by), (Some("fable"), None));
    assert_eq!(untriaged(&conn).unwrap(), vec![fixed, free]);
    let added: i64 = conn.query_row("SELECT COUNT(*) FROM queue_events WHERE item_id = ?1 AND kind = 'action' AND detail = 'add'", [fixed], |r| r.get(0)).unwrap();
    assert_eq!(added, 1);
    // The triager's model goes only to the item added without one.
    let brief = Brief { name: "n", description: "d", persona: "", model: "opus", model_reason: "Small change.", size: "small", category: "chore", automerge: false, automerge_reason: "", clarify: &[] };
    for (id, session) in [(fixed, "s1"), (free, "s2")] {
        start_triage(&conn, id, session, None).unwrap();
        assert!(finish_triage(&conn, id, session, &brief).unwrap());
    }
    let item = queue_item(&conn, fixed).unwrap();
    assert_eq!((item.model.as_deref(), item.model_reason.as_deref()), (Some("fable"), Some("Chosen when Harness added it.")));
    let item = queue_item(&conn, free).unwrap();
    assert_eq!((item.model.as_deref(), item.model_reason.as_deref(), item.fixed_model), (Some("opus"), Some("Small change."), None));
}

#[test]
fn a_pull_request_waits_for_the_user_when_its_first_item_does() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let night = add_harness_item(&conn, &p.id, "Deklonk", None).unwrap();
    let day = add_proposed_queue_item(&conn, &p.id, "Fix").unwrap();
    let pr = |id: i64, n: i64| conn.execute("UPDATE queue_items SET pr_folder = '/r', pr_number = ?2 WHERE id = ?1", params![id, n]).unwrap();
    pr(night, 1);
    pr(day, 2);
    assert!(pr_waits_for_user(&conn, "/r", 1).unwrap());
    assert!(!pr_waits_for_user(&conn, "/r", 2).unwrap());
    assert!(!pr_waits_for_user(&conn, "/r", 3).unwrap());
    assert!(!pr_waits_for_user(&conn, "/other", 1).unwrap());
}

/// A conflict item for pull request #1 in state `state` with worker pane `pane`; returns the database and its id.
fn conflict_item(state: &str, pane: Option<&str>) -> (Connection, i64) {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let first = MergedPr { number: 1, title: "T1".into(), branch: "b1".into(), note: "main".into(), into_branch: None, worktree: None, waits_for_user: false };
    let n = NewFinishing { project: &p.id, position: 0, kind: "conflict", text: "t", description: "t", model: "m", branch: Some("b1"), worktree: None, number: 1, folder: "/f", triager: None, merged: Some(&first) };
    let id = add_finishing_item(&conn, &n).unwrap();
    conn.execute("UPDATE queue_items SET state = ?2, worker_pane = ?3 WHERE id = ?1", params![id, state, pane]).unwrap();
    (conn, id)
}

#[test]
fn a_started_conflict_item_takes_more_pull_requests_and_one_that_reported_done_goes_back_to_work() {
    let two = [MergedPr { number: 1, title: "T1".into(), branch: "b1".into(), note: "main".into(), into_branch: None, worktree: None, waits_for_user: false }, MergedPr { number: 2, title: "T2".into(), branch: "b2".into(), note: "main".into(), into_branch: None, worktree: Some("/w2".into()), waits_for_user: false }];
    for (state, after) in [("working", "working"), ("talking", "talking"), ("checks", "working"), ("review", "working")] {
        let (conn, id) = conflict_item(state, Some("%1"));
        assert!(update_started_merged_item(&conn, id, "both", "#1, #2", &two).unwrap(), "{state}");
        let item = queue_item(&conn, id).unwrap();
        assert_eq!((item.state.as_str(), item.text.as_str(), item.description.as_deref(), item.merged_prs.as_slice()), (after, "both", Some("#1, #2"), two.as_slice()), "{state}");
        // The queued-only update leaves a started item alone.
        assert!(!update_merged_item(&conn, id, "other", "other", &two[..1]).unwrap(), "{state}");
    }
    // No worker, or one not yet started: the started update refuses it, and only a queued one takes the queued update.
    for (state, pane) in [("checks", None), ("queued", None), ("queued", Some("%1")), ("stopped", Some("%1"))] {
        let (conn, id) = conflict_item(state, pane);
        assert!(!update_started_merged_item(&conn, id, "both", "both", &two).unwrap(), "{state} {pane:?}");
        assert_eq!(update_merged_item(&conn, id, "both", "both", &two).unwrap(), state == "queued" && pane.is_none(), "{state} {pane:?}");
    }
}

#[test]
fn merged_item_updates_report_a_database_without_their_table() {
    let conn = Connection::open_in_memory().unwrap();
    assert!(update_started_merged_item(&conn, 1, "t", "t", &[]).unwrap_err().contains("queue_items"));
    assert!(update_merged_item(&conn, 1, "t", "t", &[]).unwrap_err().contains("queue_items"));
}
