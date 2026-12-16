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

// `harness item tick`: the brief file and the item's `updated_at`, which makes the open brief read it again.

/// A brief file with one open box and one other, in a folder of its own; its path.
fn brief_file(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-tick-{label}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("1.md");
    std::fs::write(&path, "## Approach\n- [ ] Add the line\n- [ ] Run the tests\n").unwrap();
    path
}

/// An item whose `updated_at` is `old`, so a write that moves it shows.
fn stale_item() -> (Connection, i64) {
    let (conn, item) = waiting_item();
    conn.execute("UPDATE queue_items SET updated_at = 'old' WHERE id = ?1", [item.id]).unwrap();
    (conn, item.id)
}

#[test]
fn a_tick_rewrites_the_box_and_moves_the_items_update_time() {
    let (conn, id) = stale_item();
    let path = brief_file("ok");
    tick_brief(&conn, &path, id, "Add the line").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "## Approach\n- [x] Add the line\n- [ ] Run the tests\n");
    assert_ne!(db::queue_item(&conn, id).unwrap().updated_at, "old");
}

#[test]
fn a_tick_that_matches_no_box_changes_neither_the_file_nor_the_item() {
    let (conn, id) = stale_item();
    let path = brief_file("none");
    assert_eq!(tick_brief(&conn, &path, id, "Deploy"), Err("No unticked box matches \"Deploy\".".into()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "## Approach\n- [ ] Add the line\n- [ ] Run the tests\n");
    assert_eq!(db::queue_item(&conn, id).unwrap().updated_at, "old");
}

#[test]
fn a_tick_without_a_brief_file_says_where_it_looked() {
    let (conn, id) = stale_item();
    let path = std::env::temp_dir().join("harness-tick-missing").join("1.md");
    let err = tick_brief(&conn, &path, id, "Add the line").unwrap_err();
    assert!(err.starts_with(&format!("Could not read the ticket of item {id} at {}: ", path.display())), "{err}");
    assert_eq!(db::queue_item(&conn, id).unwrap().updated_at, "old");
}

#[test]
fn a_tick_into_a_read_only_file_says_it_could_not_write() {
    let (conn, id) = stale_item();
    let path = brief_file("readonly");
    let mut perms = std::fs::metadata(&path).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&path, perms).unwrap();
    let err = tick_brief(&conn, &path, id, "Add the line").unwrap_err();
    assert!(err.starts_with(&format!("Could not write {}: ", path.display())), "{err}");
    assert_eq!(db::queue_item(&conn, id).unwrap().updated_at, "old");
    let mut perms = std::fs::metadata(&path).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&path, perms).unwrap();
}

#[test]
fn a_tick_reports_a_database_that_cannot_be_written() {
    let path = brief_file("nodb");
    assert!(tick_brief(&Connection::open_in_memory().unwrap(), &path, 1, "Add the line").unwrap_err().contains("queue_items"));
}

/// A home folder with the app's database, holding one item, and that item's brief file; the home and the item's id.
fn tick_home(label: &str) -> (std::path::PathBuf, i64) {
    let home = std::env::temp_dir().join(format!("harness-tick-home-{label}-{}", std::process::id()));
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    std::fs::create_dir_all(data.join("queue-briefs")).unwrap();
    let conn = db::open(data.join("harness.db").to_str().unwrap()).unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let id = db::add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    conn.execute("UPDATE queue_items SET updated_at = 'old' WHERE id = ?1", [id]).unwrap();
    std::fs::write(data.join(format!("queue-briefs/{id}.md")), "- [ ] Add the line\n").unwrap();
    (home, id)
}

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

#[test]
fn item_tick_ticks_the_box_in_the_brief_under_home_and_moves_the_item() {
    let (home, id) = tick_home("ok");
    item_tick_in(home.to_str(), &args(&[&format!("T{id}"), "Add the line"])).unwrap();
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    assert_eq!(std::fs::read_to_string(data.join(format!("queue-briefs/{id}.md"))).unwrap(), "- [x] Add the line\n");
    let conn = db::open_existing(data.join("harness.db")).unwrap();
    assert_ne!(db::queue_item(&conn, id).unwrap().updated_at, "old");
}

#[test]
fn item_tick_takes_the_number_with_a_hash() {
    let (home, id) = tick_home("hash");
    assert_eq!(item_tick_in(home.to_str(), &args(&[&format!("#{id}"), "Add the line"])), Ok(()));
}

#[test]
fn item_tick_without_two_words_says_how_to_use_it() {
    let usage = Err("Usage: harness item tick <number> \"<box text>\"".to_string());
    assert_eq!(item_tick(&args(&["1"])), usage);
    assert_eq!(item_tick_in(Some("/h"), &args(&["1", "a", "b"])), usage);
}

#[test]
fn item_tick_refuses_a_word_that_is_not_an_item_number() {
    assert_eq!(item_tick_in(Some("/h"), &args(&["x1", "a"])), Err("x1 is not a queue item number.".into()));
}

#[test]
fn item_tick_without_home_says_so() {
    assert_eq!(item_tick_in(None, &args(&["1", "a"])), Err("HOME is not set.".into()));
}

#[test]
fn item_tick_without_the_apps_database_says_where_it_looked() {
    let home = std::env::temp_dir().join(format!("harness-tick-home-nodb-{}", std::process::id()));
    let err = item_tick_in(home.to_str(), &args(&["1", "a"])).unwrap_err();
    let db = home.join(format!("Library/Application Support/{}/harness.db", identifier()));
    assert!(err.starts_with(&format!("Could not open {}: ", db.display())), "{err}");
}

/// A home folder with the app's database, holding a running conversation, an ended one and a queue item; the home and
/// their ids, in that order.
fn message_home(label: &str) -> (std::path::PathBuf, [i64; 3]) {
    let home = std::env::temp_dir().join(format!("harness-message-home-{label}-{}", std::process::id()));
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    std::fs::create_dir_all(&data).unwrap();
    let conn = db::open(data.join("harness.db").to_str().unwrap()).unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let talking = db::add_conversation(&conn, &p.id, "Watch the logs", &[], "").unwrap().id;
    let ended = db::add_conversation(&conn, &p.id, "Old talk", &[], "").unwrap().id;
    db::archive_queue_item(&conn, ended, false).unwrap();
    let queued = db::add_proposed_queue_item(&conn, &p.id, "One").unwrap();
    (home, [talking, ended, queued])
}

/// The messages waiting in `home`'s database, as (item, text).
fn pending_in(home: &Path) -> Vec<(i64, String)> {
    let conn = db::open_existing(home.join(format!("Library/Application Support/{}/harness.db", identifier()))).unwrap();
    db::pending_messages(&conn).unwrap().into_iter().map(|m| (m.item_id, m.text)).collect()
}

#[test]
fn message_leaves_the_trimmed_text_for_a_running_conversation() {
    let (home, [talking, ..]) = message_home("ok");
    let said = message_in(home.to_str(), &args(&[&format!("T{talking}"), "  check the logs \n"])).unwrap();
    assert_eq!(said, format!("Left the message for conversation {talking}; Harness posts it there within a few seconds while it runs."));
    assert_eq!(pending_in(&home), [(talking, "check the logs".to_string())]);
}

#[test]
fn message_refuses_an_item_that_is_not_a_conversation_and_one_that_has_ended() {
    let (home, [_, ended, queued]) = message_home("refused");
    assert_eq!(message_in(home.to_str(), &args(&[&queued.to_string(), "hi"])), Err(format!("Item {queued} is not a conversation.")));
    assert_eq!(message_in(home.to_str(), &args(&[&format!("#{ended}"), "hi"])), Err(format!("Conversation {ended} has ended.")));
    assert_eq!(message_in(home.to_str(), &args(&["999", "hi"])), Err("There is no queue item 999.".into()));
    assert_eq!(pending_in(&home), []);
}

#[test]
fn message_without_two_words_says_how_to_use_it() {
    let usage = Err("Usage: harness message <number> \"<text>\"".to_string());
    assert_eq!(message_cli(&args(&["1"])), usage);
    assert_eq!(message_in(Some("/h"), &args(&["1", "a", "b"])), usage);
}

#[test]
fn message_refuses_a_bad_number_and_empty_or_long_text() {
    assert_eq!(message_in(Some("/h"), &args(&["x1", "a"])), Err("x1 is not a queue item number.".into()));
    assert_eq!(message_in(Some("/h"), &args(&["1", " \n"])), Err("The message is empty.".into()));
    let long = "a".repeat(MAX_TEXT + 1);
    assert_eq!(message_in(Some("/h"), &args(&["1", &long])), Err(format!("The message is longer than {} characters.", MAX_TEXT)));
}

#[test]
fn message_without_home_says_so() {
    assert_eq!(message_in(None, &args(&["1", "a"])), Err("HOME is not set.".into()));
}

#[test]
fn message_without_the_apps_database_says_where_it_looked() {
    let home = std::env::temp_dir().join(format!("harness-message-home-nodb-{}", std::process::id()));
    let err = message_in(home.to_str(), &args(&["1", "a"])).unwrap_err();
    let db = home.join(format!("Library/Application Support/{}/harness.db", identifier()));
    assert!(err.starts_with(&format!("Could not open {}: ", db.display())), "{err}");
}

#[test]
fn message_reports_a_database_that_cannot_take_the_message() {
    let (home, [talking, ..]) = message_home("broken");
    let conn = db::open_existing(home.join(format!("Library/Application Support/{}/harness.db", identifier()))).unwrap();
    conn.execute_batch("CREATE TRIGGER refuse BEFORE INSERT ON pending_messages BEGIN SELECT RAISE(ABORT, 'refused'); END;").unwrap();
    assert_eq!(message_in(home.to_str(), &args(&[&talking.to_string(), "hi"])), Err("Database error: refused".into()));
}
