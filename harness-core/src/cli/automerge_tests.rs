use std::cell::Cell;

use super::*;

fn item(automerge: bool, pr: Option<(i64, &str)>) -> (Connection, i64) {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let id = db::add_untriaged_item(&conn, &p.id, "One").unwrap();
    db::set_automerge(&conn, id, automerge).unwrap();
    if let Some((number, folder)) = pr {
        conn.execute("UPDATE queue_items SET pr_number = ?2, pr_folder = ?3 WHERE id = ?1", rusqlite::params![id, number, folder]).unwrap();
    }
    (conn, id)
}

fn github_never_asked(_: &Path, _: u32) -> Result<bool, String> {
    panic!("GitHub was asked")
}

#[test]
fn stopping_turns_automerge_off_and_keeps_the_reason() {
    let (conn, id) = item(true, None);
    let said = stop_item_automerge(&conn, id, "  Which colour?  ", &github_never_asked).unwrap();
    assert!(said.contains("Automerge stopped: Which colour?") && said.contains("no pull request yet"), "{said}");
    let stopped = db::queue_item(&conn, id).unwrap();
    assert_eq!((stopped.automerge, stopped.automerge_stop_reason.as_deref(), stopped.merge_without_user_reason), (false, Some("Which colour?"), None));
}

#[test]
fn an_item_without_automerge_or_already_stopped_is_left_as_it_is() {
    let (conn, id) = item(false, Some((7, "/r")));
    assert!(stop_item_automerge(&conn, id, "Why", &github_never_asked).unwrap().contains("has no automerge, so nothing changed"));
    assert_eq!(db::queue_item(&conn, id).unwrap().automerge_stop_reason, None);
    db::stop_automerge(&conn, id, "First").unwrap();
    assert!(stop_item_automerge(&conn, id, "Second", &github_never_asked).unwrap().contains("already stopped"));
    assert_eq!(db::queue_item(&conn, id).unwrap().automerge_stop_reason.as_deref(), Some("First"));
}

#[test]
fn an_empty_reason_is_refused() {
    let (conn, id) = item(true, None);
    assert!(stop_item_automerge(&conn, id, " \n", &github_never_asked).unwrap_err().contains("Say why"));
    assert!(db::queue_item(&conn, id).unwrap().automerge);
}

#[test]
fn turning_automerge_on_again_clears_the_reason() {
    let (conn, id) = item(true, None);
    stop_item_automerge(&conn, id, "Why", &github_never_asked).unwrap();
    db::set_automerge(&conn, id, true).unwrap();
    let on = db::queue_item(&conn, id).unwrap();
    assert_eq!((on.automerge, on.automerge_stop_reason), (true, None));
}

#[test]
fn githubs_auto_merge_on_the_pull_request_is_turned_off_and_forgotten() {
    let (conn, id) = item(false, Some((7, "/r")));
    db::set_merge_requested(&conn, "/r", 7, queue::GITHUB_AUTO_MERGE).unwrap();
    let asked = Cell::new(None);
    let turn_off = |folder: &Path, number: u32| {
        asked.set(Some((folder.to_path_buf(), number)));
        Ok(true)
    };
    assert!(stop_item_automerge(&conn, id, "Why", &turn_off).unwrap().contains("pull request #7 is off too"));
    assert_eq!(asked.take(), Some(("/r".into(), 7)));
    assert_eq!(db::queue_item(&conn, id).unwrap().merge_requested, None);
}

#[test]
fn when_github_refuses_the_item_stays_stopped_and_the_error_is_given() {
    let (conn, id) = item(true, Some((7, "/r")));
    let err = stop_item_automerge(&conn, id, "Why", &|_, _| Err("HTTP 403".into())).unwrap_err();
    assert!(err.contains("Stopped automerge") && err.contains("HTTP 403"), "{err}");
    assert_eq!(db::queue_item(&conn, id).unwrap().automerge_stop_reason.as_deref(), Some("Why"));
}
