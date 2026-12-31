use super::*;

fn items(conn: &Connection, project: &str, n: usize) -> Vec<i64> {
    (0..n).map(|i| add_queue_item(conn, project, &format!("t{i}"), &[], "s", false).unwrap().id).collect()
}

fn lead_of(conn: &Connection, id: i64) -> Option<i64> {
    queue_item(conn, id).unwrap().lead_id
}

#[test]
fn a_bundle_holds_its_lead_and_four_nested_tickets() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ids = items(&conn, &p.id, 6);
    for &id in &ids[1..5] {
        nest_item(&conn, id, ids[0]).unwrap();
    }
    assert!(nest_item(&conn, ids[5], ids[0]).is_err());
    // Nesting a ticket already in the bundle again does not count it twice.
    nest_item(&conn, ids[4], ids[0]).unwrap();
    assert_eq!(nested_items(&conn, ids[0]).unwrap().iter().map(|i| i.id).collect::<Vec<_>>(), ids[1..5]);
    unnest_item(&conn, ids[1]).unwrap();
    assert_eq!(lead_of(&conn, ids[1]), None);
    nest_item(&conn, ids[5], ids[0]).unwrap();
}

#[test]
fn nesting_is_refused_under_a_nested_ticket_for_a_lead_and_outside_todo() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let q = create_project(&conn, "q").unwrap();
    let ids = items(&conn, &p.id, 4);
    let other = items(&conn, &q.id, 1)[0];
    nest_item(&conn, ids[1], ids[0]).unwrap();
    assert!(nest_item(&conn, ids[2], ids[1]).is_err(), "under a nested ticket");
    assert!(nest_item(&conn, ids[0], ids[2]).is_err(), "a lead");
    assert!(nest_item(&conn, ids[2], ids[2]).is_err(), "itself");
    assert!(nest_item(&conn, other, ids[0]).is_err(), "another project");
    conn.execute("UPDATE queue_items SET state = 'review' WHERE id = ?1", [ids[3]]).unwrap();
    assert!(nest_item(&conn, ids[3], ids[0]).is_err(), "out of Todo");
    assert!(nest_item(&conn, ids[2], ids[3]).is_err(), "under a ticket out of Todo");
}

#[test]
fn editing_or_archiving_ends_nesting() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ids = items(&conn, &p.id, 3);
    conn.execute("UPDATE queue_items SET state = 'queued'", []).unwrap();
    nest_item(&conn, ids[1], ids[0]).unwrap();
    nest_item(&conn, ids[2], ids[0]).unwrap();
    assert!(edit_queue_text(&conn, ids[1], "new text", "s2").unwrap());
    assert_eq!(lead_of(&conn, ids[1]), None);
    archive_queue_item(&conn, ids[0], false).unwrap();
    assert_eq!(lead_of(&conn, ids[2]), None);
}

#[test]
fn a_nested_ticket_starts_with_its_lead_and_goes_back_to_todo_alone() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ids = items(&conn, &p.id, 3);
    conn.execute("UPDATE queue_items SET state = 'queued'", []).unwrap();
    nest_item(&conn, ids[1], ids[0]).unwrap();
    nest_item(&conn, ids[2], ids[0]).unwrap();
    assert!(start_nested(&conn, ids[1]).unwrap());
    assert!(!start_nested(&conn, ids[1]).unwrap(), "already started");
    assert!(start_nested(&conn, ids[2]).unwrap());
    let one = queue_item(&conn, ids[1]).unwrap();
    assert_eq!((one.state.as_str(), one.branch.as_deref(), one.worker_pane.as_deref()), ("working", None, None));
    return_nested(&conn, ids[1], "no").unwrap();
    let one = queue_item(&conn, ids[1]).unwrap();
    assert_eq!((one.state.as_str(), one.lead_id, one.error.as_deref()), ("queued", None, Some("no")));
    requeue_nested(&conn, ids[2]).unwrap();
    let two = queue_item(&conn, ids[2]).unwrap();
    assert_eq!((two.state.as_str(), two.lead_id), ("queued", Some(ids[0])));
    start_nested(&conn, ids[2]).unwrap();
    unnest_bundle(&conn, ids[0]).unwrap();
    let two = queue_item(&conn, ids[2]).unwrap();
    assert_eq!((two.state.as_str(), two.lead_id), ("queued", None));
}

#[test]
fn the_lead_stays_the_item_that_opened_the_pull_request_its_tickets_share() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    // The nested ticket was added before its lead, so it has the lower id.
    let ids = items(&conn, &p.id, 2);
    let (nested, lead) = (ids[0], ids[1]);
    conn.execute("UPDATE queue_items SET state = 'queued'", []).unwrap();
    nest_item(&conn, nested, lead).unwrap();
    conn.execute("UPDATE queue_items SET state = 'checks', pr_number = 10, pr_folder = '/repo', automerge = 1", []).unwrap();
    assert_eq!(item_for_pr(&conn, "/repo", 10).unwrap(), Some(lead));
    assert!(!merge_left_to_user(&conn, "/repo", 10).unwrap());
    // A ticket in it that must not merge by itself holds the pull request.
    conn.execute("UPDATE queue_items SET no_automerge = 1 WHERE id = ?1", [nested]).unwrap();
    assert!(pr_waits_for_user(&conn, "/repo", 10).unwrap());
    assert!(merge_left_to_user(&conn, "/repo", 10).unwrap());
    // Archived with its lead, it stays nested, so the lead is still found.
    archive_queue_item(&conn, nested, false).unwrap();
    archive_queue_item(&conn, lead, false).unwrap();
    let kept: Option<i64> = conn.query_row("SELECT lead_id FROM queue_items WHERE id = ?1", [nested], |r| r.get(0)).unwrap();
    assert_eq!(kept, Some(lead));
    assert_eq!(item_for_pr(&conn, "/repo", 10).unwrap(), Some(lead));
}
