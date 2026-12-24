use super::*;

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

#[test]
fn a_merged_item_update_reports_a_database_without_their_table() {
    let conn = Connection::open_in_memory().unwrap();
    assert!(update_merged_item(&conn, 1, "t", "t", &[]).unwrap_err().contains("queue_items"));
}
