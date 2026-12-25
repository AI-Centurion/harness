use super::*;
use crate::queue::{GITHUB_AUTO_MERGE, HARNESS_WAIT};

/// A database with one item that opened pull request 7 in `/r`; returns it and the item's id.
fn item_with_pr() -> (Connection, i64) {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap().id;
    conn.execute("UPDATE queue_items SET pr_folder = '/r', pr_number = 7 WHERE id = ?1", [id]).unwrap();
    (conn, id)
}

fn reason(conn: &Connection, id: i64) -> Option<&'static str> {
    queue_item(conn, id).unwrap().merge_without_user_reason
}

#[test]
fn a_pressed_merge_shows_until_it_is_cleared_the_same_way() {
    let (conn, id) = item_with_pr();
    assert_eq!(reason(&conn, id), None);
    set_merge_requested(&conn, "/r", 7, GITHUB_AUTO_MERGE).unwrap();
    assert_eq!(reason(&conn, id), Some(GITHUB_AUTO_MERGE));
    clear_merge_requested(&conn, "/r", 7, HARNESS_WAIT).unwrap();
    assert_eq!(reason(&conn, id), Some(GITHUB_AUTO_MERGE));
    clear_merge_requested(&conn, "/r", 7, GITHUB_AUTO_MERGE).unwrap();
    assert_eq!(reason(&conn, id), None);
    set_merge_requested(&conn, "/r", 8, HARNESS_WAIT).unwrap();
    assert_eq!(reason(&conn, id), None);
}

#[test]
fn start_up_clears_only_the_waits_whose_pull_request_has_not_merged() {
    let (conn, id) = item_with_pr();
    set_merge_requested(&conn, "/r", 7, HARNESS_WAIT).unwrap();
    clear_unmerged_merge_requests(&conn, HARNESS_WAIT).unwrap();
    assert_eq!(reason(&conn, id), None);
    set_merge_requested(&conn, "/r", 7, HARNESS_WAIT).unwrap();
    add_event(&conn, id, "pr_merged", Some("7")).unwrap();
    clear_unmerged_merge_requests(&conn, HARNESS_WAIT).unwrap();
    assert_eq!(reason(&conn, id), Some(HARNESS_WAIT));
}

#[test]
fn start_up_keeps_github_auto_merge() {
    let (conn, id) = item_with_pr();
    set_merge_requested(&conn, "/r", 7, GITHUB_AUTO_MERGE).unwrap();
    clear_unmerged_merge_requests(&conn, HARNESS_WAIT).unwrap();
    assert_eq!(reason(&conn, id), Some(GITHUB_AUTO_MERGE));
}
