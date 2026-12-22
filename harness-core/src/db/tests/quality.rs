use super::*;

fn merged(number: i64) -> MergedPr {
    MergedPr {
        number,
        title: "t".into(),
        branch: "b".into(),
        note: String::new(),
        into_branch: None,
        worktree: None,
        waits_for_user: false,
    }
}

#[test]
fn quality_prs_lists_the_pull_requests_of_a_pull_requests_code_quality_items_archived_too() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let pr = merged(7);
    let add = |kind| {
        add_finishing_item(
            &conn,
            &NewFinishing {
                project: &p.id,
                position: 0,
                kind,
                text: "t",
                description: "t",
                model: "m",
                branch: Some("b"),
                worktree: None,
                number: 7,
                folder: "/f",
                triager: None,
                merged: Some(&pr),
            },
        )
        .unwrap()
    };
    let (tests, clean, conflict) = (add("tests"), add("clean"), add("conflict"));
    // One that has not opened its pull request yet still has the one it works on, which is left out.
    add("split");
    for (id, n) in [(tests, 8), (clean, 9), (conflict, 10)] {
        conn.execute(
            "UPDATE queue_items SET pr_number = ?2 WHERE id = ?1",
            [id, n],
        )
        .unwrap();
    }
    archive_queue_item(&conn, tests, false).unwrap();
    assert_eq!(quality_prs(&conn, "/f", 7).unwrap(), [8, 9]);
    assert_eq!(quality_prs(&conn, "/g", 7).unwrap(), Vec::<i64>::new());
}

#[test]
fn quality_presses_keeps_the_newest_press_of_each_step() {
    let conn = open(":memory:").unwrap();
    add_quality_press(&conn, "/f", 7, "tests").unwrap();
    conn.execute(
        "UPDATE code_quality_presses SET pressed_at = '2020-01-01T00:00:00.000Z'",
        [],
    )
    .unwrap();
    add_quality_press(&conn, "/f", 7, "tests").unwrap();
    add_quality_press(&conn, "/f", 8, "clean").unwrap();
    let presses = quality_presses(&conn, "/f", 7).unwrap();
    assert_eq!(presses.len(), 1);
    assert_eq!(presses[0].0, "tests");
    assert!(presses[0].1.as_str() > "2020-01-02");
}

#[test]
fn an_item_records_whether_its_project_was_in_production_when_it_was_added() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let before = add_queue_item(&conn, &p.id, "a", &[], "s", false).unwrap();
    set_setting(&conn, &production_key(&p.id), "1").unwrap();
    let during = add_harness_item(&conn, &p.id, "b", None).unwrap();
    assert_eq!(
        (
            before.production,
            read_item(&conn, during).unwrap().production
        ),
        (Some(false), Some(true))
    );
    // A pull request no item opened, or one an item added before Harness recorded it opened, counts as made outside it.
    conn.execute(
        "UPDATE queue_items SET pr_folder = '/f', pr_number = id + 6",
        [],
    )
    .unwrap();
    assert!(!made_in_production(&conn, "/f", before.id + 6).unwrap());
    assert!(made_in_production(&conn, "/f", during + 6).unwrap());
    // A finishing item added later for the same pull request does not change it.
    conn.execute(
        "UPDATE queue_items SET kind = 'checks', production = 0 WHERE id = ?1",
        [during],
    )
    .unwrap();
    assert!(!made_in_production(&conn, "/f", during + 6).unwrap());
    conn.execute(
        "UPDATE queue_items SET kind = NULL, production = 1 WHERE id = ?1",
        [during],
    )
    .unwrap();
    conn.execute("UPDATE queue_items SET production = NULL", [])
        .unwrap();
    assert!(!made_in_production(&conn, "/f", during + 6).unwrap());
    assert!(!made_in_production(&conn, "/f", 99).unwrap());
}
