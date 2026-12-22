use super::*;

// Archives items with these titles in order, so the last is the newest, and gives their ids.
fn archive_titled(conn: &Connection, project: &str, titles: &[&str]) -> Vec<i64> {
    titles
        .iter()
        .enumerate()
        .map(|(n, t)| {
            let id = add_queue_item(conn, project, t, &[], "s", false)
                .unwrap()
                .id;
            archive_queue_item(conn, id, false).unwrap();
            conn.execute(
                "UPDATE queue_items SET archived_at = ?2 WHERE id = ?1",
                params![id, format!("2026-01-01 00:00:{n:02}")],
            )
            .unwrap();
            id
        })
        .collect()
}

fn page_ids(conn: &Connection, project: &str, page: &ArchivePage) -> Vec<i64> {
    archived_queue_items(conn, project, false, page)
        .unwrap()
        .iter()
        .map(|a| a.item.id)
        .collect()
}

#[test]
fn an_archive_page_gives_the_next_items_newest_first() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ids = archive_titled(&conn, &p.id, &["a", "b", "c", "d", "e"]);
    let page = |offset, limit| {
        page_ids(
            &conn,
            &p.id,
            &ArchivePage {
                offset,
                limit,
                search: None,
                until_id: None,
            },
        )
    };
    assert_eq!(page(0, 2), [ids[4], ids[3]]);
    assert_eq!(page(2, 2), [ids[2], ids[1]]);
    assert_eq!(page(4, 2), [ids[0]]);
    assert!(page(5, 2).is_empty());
    // Down to a linked item past the first page, and no further; a page already past it is unchanged.
    let until = |offset, id| {
        page_ids(
            &conn,
            &p.id,
            &ArchivePage {
                offset,
                limit: 2,
                search: None,
                until_id: Some(id),
            },
        )
    };
    assert_eq!(until(0, ids[1]), [ids[4], ids[3], ids[2], ids[1]]);
    assert_eq!(until(0, ids[4]), [ids[4], ids[3]]);
    assert_eq!(until(2, ids[4]), [ids[2], ids[1]]);
}

#[test]
fn the_archive_search_matches_titles_containing_the_text_ignoring_case() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ids = archive_titled(
        &conn,
        &p.id,
        &[
            "Fix login",
            "Add 100% coverage",
            "Add 1000 coverage",
            "Rename x_y",
            "Rename xay",
            "Ünïcode TITLE\nfix in body",
        ],
    );
    conn.execute(
        "UPDATE queue_items SET description = 'Named fix' WHERE id = ?1",
        [ids[2]],
    )
    .unwrap();
    let search = |s: &str| {
        page_ids(
            &conn,
            &p.id,
            &ArchivePage {
                offset: 0,
                limit: 100,
                search: Some(s),
                until_id: None,
            },
        )
    };
    assert_eq!(search("fix"), [ids[2], ids[0]]);
    assert_eq!(search("FIX LOGIN"), [ids[0]]);
    assert_eq!(search("0%"), [ids[1]]);
    assert_eq!(search("x_y"), [ids[3]]);
    assert_eq!(search("ünïcode title"), [ids[5]]);
    assert_eq!(search("").len(), 6);
    assert_eq!(
        page_ids(
            &conn,
            &p.id,
            &ArchivePage {
                offset: 1,
                limit: 1,
                search: Some("rename"),
                until_id: None
            }
        ),
        [ids[3]]
    );
}

#[test]
fn an_archived_item_leaves_the_queue_keeps_its_row_and_its_state() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    set_setting(&conn, &production_key(&p.id), "1").unwrap();
    let a = add_queue_item(&conn, &p.id, "a", &[], "s", false)
        .unwrap()
        .id;
    let b = add_queue_item(&conn, &p.id, "b", &[], "s", false)
        .unwrap()
        .id;
    archive_queue_item(&conn, a, false).unwrap();
    archive_queue_item(&conn, b, true).unwrap();
    assert!(
        queue_items(&conn, &p.id).unwrap().is_empty() && all_queue_items(&conn).unwrap().is_empty()
    );
    assert!(queue_item(&conn, a).is_err());
    let kept = archived_queue_items(&conn, &p.id, false, &ArchivePage::ALL).unwrap();
    assert_eq!(
        kept.iter()
            .map(|a| (a.item.id, a.item.deleted, a.item.mode.as_deref()))
            .collect::<Vec<_>>(),
        [(a, false, Some("production"))]
    );
    assert_eq!(
        archived_queue_items(&conn, &p.id, true, &ArchivePage::ALL)
            .unwrap()
            .len(),
        2
    );
    // An archived row's state stays as it ended, and a new item never takes its number.
    fail_all_triage(&conn).unwrap();
    conn.execute("UPDATE queue_items SET state = 'queued' WHERE id = ?1", [a])
        .unwrap();
    assert_eq!(
        conn.query_row("SELECT state FROM queue_items WHERE id = ?1", [a], |r| {
            r.get::<_, String>(0)
        })
        .unwrap(),
        "triaging"
    );
    assert!(
        add_queue_item(&conn, &p.id, "c", &[], "s", false)
            .unwrap()
            .id
            > b
    );
}
