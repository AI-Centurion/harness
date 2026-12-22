use super::*;

#[test]
fn a_queue_row_maps_every_column_to_its_field() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s", false)
        .unwrap()
        .id;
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
            paused = 1, agent_number = 3, taken_tree = '/wt-2', agent_name = 'odd-yak', automerge = 1, automerge_reason = 'Tests cover it', brief_edited = 1, production = 1, lead_id = 5, role = 'judge',
            issue_url = 'https://issue', jira_url = 'https://jira', issue_error = 'Refused'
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
        brief_edited: true,
        merged_prs: vec![MergedPr {
            number: 9,
            title: "T".into(),
            branch: "b9".into(),
            note: "main".into(),
            into_branch: None,
            worktree: Some("/w9".into()),
            waits_for_user: false,
        }],
        archived_at: Some("a-at".into()),
        deleted: true,
        mode: Some("production".into()),
        group_id: Some(7),
        parent_id: Some(6),
        spawn_type: Some("follow_up".into()),
        spawn_kind: Some("proposed".into()),
        lead_id: Some(5),
        role: Some("judge".into()),
        issue_url: Some("https://issue".into()),
        jira_url: Some("https://jira".into()),
        issue_error: Some("Refused".into()),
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
        agent_compacting: false,
        agent_blocked: None,
        agent_asked: None,
        agent_tokens: None,
        agent_context_window: None,
        deklonk: None,
        production: Some(true),
        clarify: vec![
            crate::sessions::Ask {
                question: "Which?".into(),
                header: String::new(),
                options: vec![],
                multi_select: false,
            },
            crate::sessions::Ask {
                question: "How?".into(),
                header: "H".into(),
                options: vec![crate::sessions::Choice {
                    label: "A".into(),
                    description: "D".into(),
                }],
                multi_select: true,
            },
        ],
    };
    assert_eq!(read_item(&conn, id).unwrap(), want);
}

#[test]
fn a_queue_row_with_unreadable_json_maps_to_empty_lists() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s", false)
        .unwrap()
        .id;
    let lists = |i: QueueItem| (i.images, i.merged_prs, i.clarify);
    conn.execute(
        "UPDATE queue_items SET images = 'x', merged_prs = NULL, clarify = NULL WHERE id = ?1",
        [id],
    )
    .unwrap();
    assert_eq!(
        lists(read_item(&conn, id).unwrap()),
        (vec![], vec![], vec![])
    );
    conn.execute(
        "UPDATE queue_items SET merged_prs = 'x', clarify = 'x' WHERE id = ?1",
        [id],
    )
    .unwrap();
    assert_eq!(
        lists(read_item(&conn, id).unwrap()),
        (vec![], vec![], vec![])
    );
    let fresh = read_item(&conn, id).unwrap();
    assert_eq!(
        (
            fresh.description,
            fresh.pr_number,
            fresh.overnight,
            fresh.paused,
            fresh.deleted,
            fresh.agent_written
        ),
        (None, None, false, false, false, false)
    );
}

#[test]
fn a_queue_row_with_a_column_of_the_wrong_type_is_an_error() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s", false)
        .unwrap()
        .id;
    let columns: Vec<&str> = QUEUE_COLUMNS.split(", ").collect();
    for n in 0..columns.len() {
        let mut cols = columns.clone();
        cols[n] = "X'00'";
        let got = conn.query_row(
            &format!("SELECT {} FROM queue_items WHERE id = ?1", cols.join(", ")),
            [id],
            to_queue_item,
        );
        // `overlaps` (column 11) is worked out when the list is read, so its column is never read.
        match got {
            Err(rusqlite::Error::InvalidColumnType(i, ..)) => assert_eq!(i, n, "{}", columns[n]),
            other => assert!(n == 11 && other.is_ok(), "{}: {other:?}", columns[n]),
        }
    }
}
