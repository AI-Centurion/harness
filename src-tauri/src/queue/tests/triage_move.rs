//! A triager moving an item to another project.

use super::*;

/// A database with projects "Home", "Away" (with a project context) and an archived "Old", and an item Triaging in Home
/// under session "s1"; the connection, the three projects' ids and the item's id.
fn triage_move_db() -> (rusqlite::Connection, [String; 3], i64) {
    let c = db::open(":memory:").unwrap();
    let home = db::create_project(&c, "Home").unwrap().id;
    let away = db::create_project(&c, "Away").unwrap().id;
    db::add_project_context(&c, &away, "/code/away").unwrap();
    let old = db::create_project(&c, "Old").unwrap().id;
    db::archive_project(&c, &old).unwrap();
    let id = db::add_queue_item(&c, &home, "Fix away", &[], "s1", false)
        .unwrap()
        .id;
    (c, [home, away, old], id)
}

/// Makes `c` refuse every change to a queue item that `when` (SQL on OLD and NEW) picks.
fn refuse_updates(c: &rusqlite::Connection, when: &str) {
    c.execute_batch(&format!("CREATE TRIGGER refuse BEFORE UPDATE ON queue_items WHEN {when} BEGIN SELECT RAISE(ABORT, 'refused'); END;")).unwrap();
}

#[test]
fn a_triager_naming_another_project_moves_the_item_there_to_triage_again() {
    let (c, [_, away, _], id) = triage_move_db();
    let session = triage_move(&c, id, "s1", &json!({ "move_to": format!(" {away} ") }))
        .unwrap()
        .unwrap();
    let it = db::queue_item(&c, id).unwrap();
    assert_eq!(
        (
            it.project_id.as_str(),
            it.state.as_str(),
            it.triager_session_id.as_deref()
        ),
        (away.as_str(), "triaging", Some(session.as_str()))
    );
    assert_ne!(session, "s1");
}

#[test]
fn a_triager_naming_its_own_an_archived_or_an_unknown_project_or_none_leaves_the_item() {
    let (c, [home, _, old], id) = triage_move_db();
    for b in [
        json!({ "move_to": home }),
        json!({ "move_to": old }),
        json!({ "move_to": "nope" }),
        json!({ "move_to": 3 }),
        json!({}),
    ] {
        assert_eq!(triage_move(&c, id, "s1", &b), Ok(None), "{b}");
        let it = db::queue_item(&c, id).unwrap();
        assert_eq!(
            (
                it.project_id.as_str(),
                it.state.as_str(),
                it.triager_session_id.as_deref()
            ),
            (home.as_str(), "triaging", Some("s1"))
        );
    }
}

#[test]
fn a_triager_whose_item_was_taken_or_deleted_moves_nothing() {
    let (c, [home, away, _], id) = triage_move_db();
    let b = json!({ "move_to": away });
    assert_eq!(triage_move(&c, id, "old-run", &b), Ok(None));
    assert_eq!(db::queue_item(&c, id).unwrap().project_id, home);
    assert_eq!(triage_move(&c, 999, "s1", &b), Ok(None));
}

#[test]
fn a_triage_move_that_fails_part_way_changes_nothing() {
    let (c, [home, _, _], id) = triage_move_db();
    // The project is gone by the time of the move: the hold is rolled back with it.
    assert_eq!(
        record_triage_move(&c, id, "s1", "gone"),
        Err("No project with id gone.".into())
    );
    let it = db::queue_item(&c, id).unwrap();
    assert_eq!(
        (it.project_id.as_str(), it.state.as_str()),
        (home.as_str(), "triaging")
    );
}

#[test]
fn a_triager_is_shown_the_other_projects_it_may_move_an_item_to() {
    let (c, [home, away, _], _) = triage_move_db();
    let others = other_projects(db::list_projects(&c, true).unwrap(), &home);
    assert_eq!(
        others.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Away"]
    );
    assert_eq!(
        move_target(&away, &others).map(|p| p.name.as_str()),
        Some("Away")
    );
    let bare = db::create_project(&c, "Bare").unwrap();
    assert_eq!(
        other_projects_section(&[others[0].clone(), bare.clone()]),
        format!("\nThe other projects, which move_to may name (id: name, then the paths of its project contexts):\n- {away}: Away (/code/away)\n- {}: Bare (no project contexts)\n", bare.id),
    );
    assert_eq!(other_projects_section(&[]), "");
}

#[test]
fn a_triage_move_the_database_refuses_changes_nothing() {
    for when in [
        "NEW.state = 'hold'",
        "NEW.project_id <> OLD.project_id",
        "NEW.triager_session_id <> OLD.triager_session_id",
    ] {
        let (c, [home, away, _], id) = triage_move_db();
        refuse_updates(&c, when);
        assert_eq!(
            record_triage_move(&c, id, "s1", &away),
            Err("Database error: refused".into()),
            "{when}"
        );
        let it = db::queue_item(&c, id).unwrap();
        assert_eq!(
            (
                it.project_id.as_str(),
                it.state.as_str(),
                it.triager_session_id.as_deref()
            ),
            (home.as_str(), "triaging", Some("s1"))
        );
    }
}

#[test]
fn a_triage_move_inside_another_transaction_is_refused() {
    let (c, [_, away, _], id) = triage_move_db();
    c.execute_batch("BEGIN").unwrap();
    assert!(record_triage_move(&c, id, "s1", &away)
        .unwrap_err()
        .contains("transaction"));
}

#[test]
fn a_triage_move_that_cannot_list_the_projects_says_why() {
    let (c, [_, away, _], id) = triage_move_db();
    c.execute_batch("DROP TABLE project_contexts").unwrap();
    assert!(triage_move(&c, id, "s1", &json!({ "move_to": away }))
        .unwrap_err()
        .contains("project_contexts"));
}
