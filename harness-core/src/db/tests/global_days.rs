use super::*;

#[test]
fn finished_per_day_counts_finished_items_by_day_in_one_project_or_all() {
    let conn = open(":memory:").unwrap();
    let (p, q) = (
        create_project(&conn, "p").unwrap(),
        create_project(&conn, "q").unwrap(),
    );
    let new = |project: &str| {
        add_queue_item(&conn, project, "t", &[], "s", false)
            .unwrap()
            .id
    };
    let (a, b, other, gone) = (new(&p.id), new(&p.id), new(&q.id), new(&p.id));
    let talk = add_conversation(&conn, &p.id, "hi", &[], "").unwrap().id;
    new(&p.id);
    for (id, deleted, day) in [
        (a, false, "2026-03-01"),
        (b, false, "2026-03-03"),
        (other, false, "2026-03-03"),
        (gone, true, "2026-03-01"),
        (talk, false, "2026-03-01"),
    ] {
        archive_queue_item(&conn, id, deleted).unwrap();
        conn.execute(
            "UPDATE queue_items SET archived_at = ?2 || 'T12:00:00.000Z' WHERE id = ?1",
            params![id, day],
        )
        .unwrap();
    }
    let days = |v: &[(&str, i64)]| {
        v.iter()
            .map(|(d, n)| (d.to_string(), *n))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        finished_per_day(&conn, None),
        Ok(days(&[("2026-03-01", 1), ("2026-03-03", 2)]))
    );
    assert_eq!(
        finished_per_day(&conn, Some(&p.id)),
        Ok(days(&[("2026-03-01", 1), ("2026-03-03", 1)]))
    );
}

#[test]
fn prompt_sizes_are_averaged_by_day() {
    let conn = open(":memory:").unwrap();
    assert_eq!(prompt_sizes_per_day(&conn), Ok(vec![]));
    record_prompt_size(&conn, 100, 80).unwrap();
    record_prompt_size(&conn, 300, 200).unwrap();
    conn.execute(
        "INSERT INTO prompt_sizes VALUES ('2026-03-01T09:00:00.000Z', 50, 50)",
        [],
    )
    .unwrap();
    let today: String = conn
        .query_row("SELECT date('now')", [], |r| r.get(0))
        .unwrap();
    let want = vec![
        PromptSizeDay {
            day: "2026-03-01".into(),
            count: 1,
            avg_in: 50.0,
            avg_out: 50.0,
        },
        PromptSizeDay {
            day: today,
            count: 2,
            avg_in: 200.0,
            avg_out: 140.0,
        },
    ];
    assert_eq!(prompt_sizes_per_day(&conn), Ok(want));
}
