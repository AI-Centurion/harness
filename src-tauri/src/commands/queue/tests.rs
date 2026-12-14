use super::*;

#[test]
fn only_a_fable_caller_adds_cleanup_items() {
    assert!(cleanup_allowed(Some("fable")).is_ok());
    for model in [Some("opus"), Some("sonnet"), Some("haiku"), None] {
        assert!(cleanup_allowed(model).unwrap_err().contains("harness queue add"));
    }
}

#[test]
fn a_worker_keeps_the_tree_recorded_on_it_while_its_folder_is_there() {
    let dir = std::env::temp_dir();
    let held = db::QueueItem { worktree: Some(dir.to_string_lossy().into_owned()), ..Default::default() };
    assert_eq!(kept_tree(&held), Some(dir.to_str().unwrap()));
    let gone = db::QueueItem { worktree: Some("/nowhere/wt-2-odd-yak".into()), ..Default::default() };
    assert_eq!(kept_tree(&gone), None);
    assert_eq!(kept_tree(&db::QueueItem::default()), None);
}

#[test]
fn a_worker_given_a_new_tree_is_told_its_path_branch_and_whether_its_files_came_back() {
    let slot = Path::new("/h/wt-3-odd-yak");
    assert_eq!(new_tree_answer(slot, "b", true), "/h/wt-3-odd-yak, with b checked out; your uncommitted files were restored. Work only there.");
    assert_eq!(new_tree_answer(slot, "b", false), "/h/wt-3-odd-yak, with b checked out. Work only there.");
    assert_eq!(left_in("/h/wt-1-odd-yak"), "harness: left in /h/wt-1-odd-yak on ");
}

fn waiting_item() -> (Connection, db::QueueItem) {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let id = db::add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    let item = db::queue_item(&conn, id).unwrap();
    (conn, item)
}

#[test]
fn a_tree_got_at_once_ends_the_wait_without_recording_one() {
    let (conn, item) = waiting_item();
    let got = wait_for_tree(&conn, &item, "harness worktree", &|| Ok(git::Take::Got("/h/wt-1".into())));
    assert_eq!(got, Ok(std::path::PathBuf::from("/h/wt-1")));
    assert_eq!(db::queue_item(&conn, item.id).unwrap().waiting, None);
}

#[test]
fn a_wait_records_why_and_tries_again_until_a_tree_comes() {
    let (conn, item) = waiting_item();
    let tries = std::cell::Cell::new(0);
    let take = || {
        tries.set(tries.get() + 1);
        Ok(if tries.get() < 3 { git::Take::Wait("all 4 in use".into()) } else { git::Take::Got("/h/wt-2".into()) })
    };
    let got = wait_for_tree_every(&conn, &item, "harness worktree", &take, Duration::from_secs(60), Duration::ZERO);
    assert_eq!((got, tries.get()), (Ok(std::path::PathBuf::from("/h/wt-2")), 3));
    assert_eq!(db::queue_item(&conn, item.id).unwrap().waiting.as_deref(), Some("all 4 in use"));
}

#[test]
fn a_wait_past_its_limit_pauses_and_says_how_to_keep_waiting() {
    let (conn, item) = waiting_item();
    let tries = std::cell::Cell::new(0);
    let take = || {
        tries.set(tries.get() + 1);
        Ok(git::Take::Wait("all 4 in use".into()))
    };
    let got = wait_for_tree_every(&conn, &item, "harness worktree b", &take, Duration::ZERO, Duration::ZERO);
    assert_eq!(got, Err("Still waiting for a working tree (all 4 in use). Run `harness worktree b` again to keep waiting.".into()));
    assert_eq!(tries.get(), 1);
    let after = db::queue_item(&conn, item.id).unwrap();
    assert_eq!(after.waiting, None);
    assert!(after.waiting_since.is_some());
}

#[test]
fn a_take_that_fails_ends_the_wait_with_its_error() {
    let (conn, item) = waiting_item();
    let got = wait_for_tree_every(&conn, &item, "harness worktree", &|| Err("no queue".into()), Duration::from_secs(60), Duration::ZERO);
    assert_eq!(got, Err("no queue".into()));
    assert_eq!(db::queue_item(&conn, item.id).unwrap().waiting, None);
}
