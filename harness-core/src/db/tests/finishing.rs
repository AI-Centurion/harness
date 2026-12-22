use super::*;

#[test]
fn a_conflict_item_keeps_its_title_and_gets_its_description_updated_until_it_starts() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let n = NewFinishing {
        project: &p.id,
        position: 0,
        kind: "conflict",
        text: "Resolve conflicts",
        description: "Pull request #1: A",
        model: "m",
        branch: Some("b"),
        worktree: None,
        number: 1,
        folder: "/f",
        triager: None,
        merged: None,
    };
    let id = add_finishing_item(&conn, &n).unwrap();
    let item = read_item(&conn, id).unwrap();
    assert_eq!(
        (item.text.as_str(), item.description.as_deref()),
        ("Resolve conflicts", Some("Pull request #1: A"))
    );
    assert!(update_merged_item(
        &conn,
        id,
        "Resolve conflicts",
        "Pull requests #1, #2: A; B",
        &[]
    )
    .unwrap());
    let item = read_item(&conn, id).unwrap();
    assert_eq!(
        (item.text.as_str(), item.description.as_deref()),
        ("Resolve conflicts", Some("Pull requests #1, #2: A; B"))
    );
    conn.execute(
        "UPDATE queue_items SET state = 'working' WHERE id = ?1",
        [id],
    )
    .unwrap();
    assert!(!update_merged_item(&conn, id, "x", "y", &[]).unwrap());
}

/// A conflict item for pull request #1 in state `state` with worker pane `pane`; returns the database and its id.
fn conflict_item(state: &str, pane: Option<&str>) -> (Connection, i64) {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let first = MergedPr {
        number: 1,
        title: "T1".into(),
        branch: "b1".into(),
        note: "main".into(),
        into_branch: None,
        worktree: None,
        waits_for_user: false,
    };
    let n = NewFinishing {
        project: &p.id,
        position: 0,
        kind: "conflict",
        text: "t",
        description: "t",
        model: "m",
        branch: Some("b1"),
        worktree: None,
        number: 1,
        folder: "/f",
        triager: None,
        merged: Some(&first),
    };
    let id = add_finishing_item(&conn, &n).unwrap();
    conn.execute(
        "UPDATE queue_items SET state = ?2, worker_pane = ?3 WHERE id = ?1",
        params![id, state, pane],
    )
    .unwrap();
    (conn, id)
}

#[test]
fn a_started_conflict_item_takes_more_pull_requests_and_one_that_reported_done_goes_back_to_work() {
    let two = [
        MergedPr {
            number: 1,
            title: "T1".into(),
            branch: "b1".into(),
            note: "main".into(),
            into_branch: None,
            worktree: None,
            waits_for_user: false,
        },
        MergedPr {
            number: 2,
            title: "T2".into(),
            branch: "b2".into(),
            note: "main".into(),
            into_branch: None,
            worktree: Some("/w2".into()),
            waits_for_user: false,
        },
    ];
    for (state, after) in [
        ("working", "working"),
        ("talking", "talking"),
        ("checks", "working"),
        ("review", "working"),
    ] {
        let (conn, id) = conflict_item(state, Some("%1"));
        assert!(
            update_started_merged_item(&conn, id, "both", "#1, #2", &two).unwrap(),
            "{state}"
        );
        let item = queue_item(&conn, id).unwrap();
        assert_eq!(
            (
                item.state.as_str(),
                item.text.as_str(),
                item.description.as_deref(),
                item.merged_prs.as_slice()
            ),
            (after, "both", Some("#1, #2"), two.as_slice()),
            "{state}"
        );
        // The queued-only update leaves a started item alone.
        assert!(
            !update_merged_item(&conn, id, "other", "other", &two[..1]).unwrap(),
            "{state}"
        );
    }
    // No worker, or one not yet started: the started update refuses it, and only a queued one takes the queued update.
    for (state, pane) in [
        ("checks", None),
        ("queued", None),
        ("queued", Some("%1")),
        ("stopped", Some("%1")),
    ] {
        let (conn, id) = conflict_item(state, pane);
        assert!(
            !update_started_merged_item(&conn, id, "both", "both", &two).unwrap(),
            "{state} {pane:?}"
        );
        assert_eq!(
            update_merged_item(&conn, id, "both", "both", &two).unwrap(),
            state == "queued" && pane.is_none(),
            "{state} {pane:?}"
        );
    }
}

#[test]
fn merged_item_updates_report_a_database_without_their_table() {
    let conn = Connection::open_in_memory().unwrap();
    assert!(update_started_merged_item(&conn, 1, "t", "t", &[])
        .unwrap_err()
        .contains("queue_items"));
    assert!(update_merged_item(&conn, 1, "t", "t", &[])
        .unwrap_err()
        .contains("queue_items"));
}
