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

/// A home folder whose app database has item 1, with automerge, worked on in pane `%1`.
fn worker_home(label: &str) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("harness-automerge-home-{label}-{}", std::process::id()));
    let data = home.join(format!("Library/Application Support/{}", crate::identifier()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&data).unwrap();
    let conn = db::open(data.join("harness.db").to_str().unwrap()).unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let id = db::add_untriaged_item(&conn, &p.id, "One").unwrap();
    db::set_automerge(&conn, id, true).unwrap();
    conn.execute("UPDATE queue_items SET worker_pane = '%1' WHERE id = ?1", [id]).unwrap();
    home
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_command_stops_the_automerge_of_the_callers_own_item() {
    let home = worker_home("own");
    let said = automerge_stop_in(home.to_str(), Some("%1".into()), &words(&["Which colour?"])).unwrap();
    assert!(said.starts_with("Stopped automerge for item 1."), "{said}");
    let conn = crate::cli::app_db_in(home.to_str().unwrap()).unwrap();
    assert_eq!(db::queue_item(&conn, 1).unwrap().automerge_stop_reason.as_deref(), Some("Which colour?"));
}

#[test]
fn the_command_needs_one_reason_a_worker_pane_and_home() {
    let home = worker_home("refused");
    let usage = Err(crate::usage("automerge stop"));
    assert_eq!(automerge_stop_in(home.to_str(), Some("%1".into()), &words(&[])), usage);
    assert_eq!(automerge_stop_in(home.to_str(), Some("%1".into()), &words(&["a", "b"])), usage);
    assert_eq!(automerge_stop_in(home.to_str(), None, &words(&["Why"])), Err(NOT_A_WORKER.into()));
    assert_eq!(automerge_stop_in(home.to_str(), Some("%9".into()), &words(&["Why"])), Err(NOT_A_WORKER.into()));
    assert_eq!(automerge_stop_in(None, Some("%1".into()), &words(&["Why"])), Err("HOME is not set.".into()));
    let unopened = automerge_stop_in(Some("/nowhere"), Some("%1".into()), &words(&["Why"])).unwrap_err();
    assert!(unopened.starts_with("Could not open /nowhere/") && unopened.ends_with(crate::cli::RETRY_WITHOUT_SANDBOX), "{unopened}");
}

#[test]
fn githubs_auto_merge_is_turned_off_only_when_it_is_on() {
    let disabled = Cell::new(0);
    let disable = |folder: &Path, number: u32| {
        assert_eq!((folder, number), (Path::new("/r"), 7));
        disabled.set(disabled.get() + 1);
        Ok(())
    };
    assert_eq!(turn_off_when_on(Path::new("/r"), 7, &|_, _| Ok(false), &disable), Ok(false));
    assert_eq!(disabled.get(), 0);
    assert_eq!(turn_off_when_on(Path::new("/r"), 7, &|_, _| Ok(true), &disable), Ok(true));
    assert_eq!(disabled.get(), 1);
    assert_eq!(turn_off_when_on(Path::new("/r"), 7, &|_, _| Err("offline".into()), &disable), Err("offline".into()));
    assert_eq!(turn_off_when_on(Path::new("/r"), 7, &|_, _| Ok(true), &|_, _| Err("refused".into())), Err("refused".into()));
    assert_eq!(disabled.get(), 1);
}

#[test]
fn a_reason_longer_than_max_text_is_refused() {
    let (conn, id) = item(true, None);
    let err = stop_item_automerge(&conn, id, &"r".repeat(MAX_TEXT + 1), &github_never_asked).unwrap_err();
    assert_eq!(err, format!("The reason is longer than {MAX_TEXT} bytes."));
    assert!(stop_item_automerge(&conn, id, &"r".repeat(MAX_TEXT), &github_never_asked).is_ok());
}
