use super::*;

#[test]
fn only_a_fable_caller_adds_cleanup_items() {
    assert!(cleanup_allowed(Some("fable")).is_ok());
    for model in [Some("opus"), Some("sonnet"), Some("haiku"), None] {
        assert!(cleanup_allowed(model).unwrap_err().contains("harness queue add"));
    }
}

// The Add, Accept, Retry and Request changes buttons: their checks and database writes, which run before the triager
// starts on a thread of its own (`spawn_triager`).

/// A database with one project; its id.
fn memory_db() -> (Db, String) {
    let conn = db::open(":memory:").unwrap();
    let project = db::create_project(&conn, "p").unwrap().id;
    (Db::new(conn), project)
}

/// A database without tables, so every write fails.
fn broken_db() -> Db {
    Db::new(Connection::open_in_memory().unwrap())
}

fn item(db: &Db, id: i64) -> db::QueueItem {
    with_db(db, |c| db::queue_item(c, id)).unwrap()
}

/// Item `id`'s events of kind `kind`, oldest first: their details.
fn events(db: &Db, id: i64, kind: &str) -> Vec<String> {
    with_db(db, |c| {
        let mut stmt = c.prepare("SELECT COALESCE(detail, '') FROM queue_events WHERE item_id = ?1 AND kind = ?2 ORDER BY rowid").unwrap();
        let rows = stmt.query_map(rusqlite::params![id, kind], |r| r.get(0)).unwrap();
        Ok(rows.collect::<Result<Vec<String>, _>>().unwrap())
    })
    .unwrap()
}

/// Makes the database refuse to record an event of `kind`, so the write that records it fails.
fn refuse_event(db: &Db, kind: &str) {
    let sql = format!("CREATE TRIGGER refuse BEFORE INSERT ON queue_events WHEN NEW.kind = '{kind}' BEGIN SELECT RAISE(ABORT, 'event refused'); END;");
    with_db(db, |c| c.execute_batch(&sql).map_err(|e| e.to_string())).unwrap();
}

/// Sets item `id`'s state as the scheduler or a triager would.
fn set_state(db: &Db, id: i64, state: &str) {
    with_db(db, |c| c.execute("UPDATE queue_items SET state = ?2 WHERE id = ?1", rusqlite::params![id, state]).map_err(|e| e.to_string())).unwrap();
}

#[test]
fn add_writes_a_triaging_item_with_its_trimmed_text() {
    let (db, project) = memory_db();
    let (id, session) = record_add(&db, &project, "  Fix it \n", &[], true).unwrap();
    let it = item(&db, id);
    assert_eq!((it.state.as_str(), it.text.as_str(), it.triager_session_id.as_deref(), it.agent_written), ("triaging", "Fix it", Some(session.as_str()), true));
    assert_eq!(events(&db, id, "action"), ["add"]);
}

#[test]
fn add_takes_an_image_without_text() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, " ", &["a.png".to_string()], false).unwrap();
    assert_eq!(item(&db, id).images, ["a.png"]);
}

#[test]
fn add_without_text_or_image_writes_nothing() {
    let (db, project) = memory_db();
    assert_eq!(record_add(&db, &project, " \n", &[], false).unwrap_err(), "Write what the work is, or add an image.");
    assert!(with_db(&db, db::all_queue_items).unwrap().is_empty());
}

#[test]
fn add_reports_a_database_that_cannot_be_written() {
    assert!(record_add(&broken_db(), "p", "Fix it", &[], false).unwrap_err().contains("no such table: queue_items"));
}

#[test]
fn add_reports_an_event_that_cannot_be_written() {
    let (db, project) = memory_db();
    refuse_event(&db, "action");
    assert!(record_add(&db, &project, "Fix it", &[], false).unwrap_err().contains("event refused"));
}

#[test]
fn accept_moves_a_proposed_item_to_triaging() {
    let (db, project) = memory_db();
    let id = with_db(&db, |c| db::add_proposed_queue_item(c, &project, "Fix it")).unwrap();
    let session = record_accept(&db, id).unwrap();
    let it = item(&db, id);
    assert_eq!((it.state.as_str(), it.triager_session_id.as_deref()), ("triaging", Some(session.as_str())));
    assert_eq!(events(&db, id, "action"), ["accept"]);
}

#[test]
fn accept_refuses_an_item_no_longer_proposed() {
    let (db, project) = memory_db();
    let id = with_db(&db, |c| db::add_proposed_queue_item(c, &project, "Fix it")).unwrap();
    record_accept(&db, id).unwrap();
    assert_eq!(record_accept(&db, id).unwrap_err(), "This item is no longer waiting to be added.");
    assert_eq!(events(&db, id, "action"), ["accept"]);
}

#[test]
fn accept_reports_an_event_that_cannot_be_written() {
    let (db, project) = memory_db();
    let id = with_db(&db, |c| db::add_proposed_queue_item(c, &project, "Fix it")).unwrap();
    refuse_event(&db, "action");
    assert!(record_accept(&db, id).unwrap_err().contains("event refused"));
}

#[test]
fn retry_moves_a_failed_item_back_to_triaging_under_a_new_session() {
    let (db, project) = memory_db();
    let (id, first) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    with_db(&db, |c| db::fail_triage(c, id, &first, "no repo")).unwrap();
    let session = record_retry(&db, id).unwrap();
    let it = item(&db, id);
    assert_ne!(session, first);
    assert_eq!((it.state.as_str(), it.triager_session_id.as_deref(), it.error), ("triaging", Some(session.as_str()), None));
    assert_eq!(events(&db, id, "action"), ["add", "restart"]);
}

#[test]
fn move_sends_a_queued_item_to_triage_in_its_new_project_under_a_new_session() {
    let (db, project) = memory_db();
    let other = with_db(&db, |c| db::create_project(c, "q")).unwrap().id;
    let (id, first) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    with_db(&db, |c| c.execute("UPDATE queue_items SET state = 'queued' WHERE id = ?1", [id]).map_err(|e| e.to_string())).unwrap();
    let session = record_move(&db, id, &other).unwrap();
    let it = item(&db, id);
    assert_ne!(session, first);
    assert_eq!((it.project_id.as_str(), it.state.as_str(), it.triager_session_id.as_deref()), (other.as_str(), "triaging", Some(session.as_str())));
}

#[test]
fn move_refuses_an_item_a_worker_has_taken() {
    let (db, project) = memory_db();
    let other = with_db(&db, |c| db::create_project(c, "q")).unwrap().id;
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    assert_eq!(record_move(&db, id, &other).unwrap_err(), format!("Item {id} is triaging: only a queued or held item can be moved."));
    assert_eq!(item(&db, id).project_id, project);
}

#[test]
fn retry_reports_a_database_that_cannot_be_written() {
    assert!(record_retry(&broken_db(), 1).unwrap_err().contains("no such table: queue_items"));
}

#[test]
fn retry_reports_an_event_that_cannot_be_written() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    refuse_event(&db, "action");
    assert!(record_retry(&db, id).unwrap_err().contains("event refused"));
}

#[test]
fn request_changes_sends_a_held_item_back_to_triage_with_the_note() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    set_state(&db, id, "hold");
    let session = record_request_changes(&db, id, "  Use the other file \n").unwrap();
    let it = item(&db, id);
    assert_eq!((it.state.as_str(), it.triager_session_id.as_deref(), it.note.as_deref()), ("triaging", Some(session.as_str()), Some("Use the other file")));
    assert_eq!(events(&db, id, "note"), ["Requested changes:\n\nUse the other file"]);
    assert_eq!(events(&db, id, "action"), ["add", "message"]);
}

#[test]
fn request_changes_without_a_note_writes_nothing() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    set_state(&db, id, "hold");
    assert_eq!(record_request_changes(&db, id, " \n").unwrap_err(), "Write what to change.");
    assert_eq!(item(&db, id).state, "hold");
}

#[test]
fn request_changes_reports_a_database_that_cannot_be_written() {
    assert!(record_request_changes(&broken_db(), 1, "Use the other file").unwrap_err().contains("no such table: queue_items"));
}

#[test]
fn request_changes_reports_a_note_that_cannot_be_written() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    refuse_event(&db, "note");
    assert!(record_request_changes(&db, id, "Use the other file").unwrap_err().contains("event refused"));
}

#[test]
fn request_changes_reports_an_event_that_cannot_be_written() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    // The note goes in, the action after it does not.
    refuse_event(&db, "action");
    assert!(record_request_changes(&db, id, "Use the other file").unwrap_err().contains("event refused"));
}

// start_or_fail and describe_failed_start: what the thread `spawn_triager` starts does with the outcome.

#[test]
fn a_triager_that_starts_leaves_its_item_triaging() {
    let (db, project) = memory_db();
    let (id, session) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    assert_eq!(start_or_fail(&db, id, &session, || Ok(())), Ok(()));
    let it = item(&db, id);
    assert_eq!((it.state.as_str(), it.error), ("triaging", None));
}

#[test]
fn a_triager_that_cannot_start_fails_its_item_with_the_error() {
    let (db, project) = memory_db();
    let (id, session) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    assert_eq!(start_or_fail(&db, id, &session, || Err("The repository is not there.".into())), Ok(()));
    let it = item(&db, id);
    assert_eq!((it.state.as_str(), it.error.as_deref()), ("failed", Some("The repository is not there.")));
}

#[test]
fn a_failed_start_leaves_an_item_a_later_run_has_taken() {
    let (db, project) = memory_db();
    let (id, old) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    let new = record_retry(&db, id).unwrap();
    assert_eq!(start_or_fail(&db, id, &old, || Err("The repository is not there.".into())), Ok(()));
    let it = item(&db, id);
    assert_eq!((it.state.as_str(), it.triager_session_id.as_deref(), it.error), ("triaging", Some(new.as_str()), None));
}

#[test]
fn a_failure_that_cannot_be_recorded_is_returned_for_the_log() {
    let started = start_or_fail(&broken_db(), 7, "s", || Err("The repository is not there.".into()));
    assert!(started.as_ref().unwrap_err().contains("no such table: queue_items"));
    assert_eq!(describe_failed_start(7, started).unwrap(), "queue: item 7: Database error: no such table: queue_items");
}

#[test]
fn a_start_that_worked_logs_nothing() {
    assert_eq!(describe_failed_start(7, Ok(())), None);
}

// write_then_triage: the button returns once the writes are done, and starts the triager only when they worked.

/// Runs `write_then_triage` with no app; the item and session `start` was given, if it ran.
fn run_button(write: impl FnOnce(&()) -> Result<(i64, String), String> + Send + 'static) -> (Result<(), String>, Option<(i64, String)>) {
    let started = std::sync::Arc::new(std::sync::Mutex::new(None));
    let record = started.clone();
    let result = tauri::async_runtime::block_on(write_then_triage((), write, move |_, id, session| *record.lock().unwrap() = Some((id, session))));
    let started = started.lock().unwrap().take();
    (result, started)
}

#[test]
fn a_button_whose_writes_worked_starts_the_triager_of_its_item() {
    assert_eq!(run_button(|_| Ok((7, "s".into()))), (Ok(()), Some((7, "s".to_string()))));
}

#[test]
fn a_button_whose_check_fails_returns_the_error_and_starts_nothing() {
    assert_eq!(run_button(|_| Err("Write what to change.".into())), (Err("Write what to change.".to_string()), None));
}

#[test]
fn a_button_whose_writes_panic_returns_an_error_and_starts_nothing() {
    let (result, started) = run_button(|_| panic!("lost the database"));
    assert!(result.unwrap_err().contains("panic"));
    assert_eq!(started, None);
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
    let long = "a".repeat(tools::MAX_TEXT + 1);
    assert_eq!(message_in(Some("/h"), &args(&["1", &long])), Err(format!("The message is longer than {} characters.", tools::MAX_TEXT)));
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

#[test]
fn refuse_move_keeps_an_item_out_of_its_own_project_and_away_from_workers() {
    let to = db::create_project(&db::open(":memory:").unwrap(), "Beta").unwrap();
    assert_eq!(refuse_move(7, "queued", &to.id, &to), Err("Item 7 is already in Beta.".into()));
    assert_eq!(refuse_move(7, "working", &to.id, &to), Err("Item 7 is already in Beta.".into()));
    assert_eq!(refuse_move(7, "queued", "other", &to), Ok(()));
    assert_eq!(refuse_move(7, "hold", "other", &to), Ok(()));
    for state in ["triaging", "working", "checks", "failed", "proposed", "talking"] {
        assert_eq!(refuse_move(7, state, "other", &to), Err(format!("Item 7 is {state}: only a queued or held item can be moved.")));
    }
}

/// A home folder with the app's database: projects "Alpha" (with a project context), "Beta", "beta" and an archived
/// "Old", and a queued item in Alpha; the home, the four projects' ids and the item's id.
fn move_home(label: &str) -> (std::path::PathBuf, [String; 4], i64) {
    let home = std::env::temp_dir().join(format!("harness-move-home-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    std::fs::create_dir_all(&data).unwrap();
    let conn = db::open(data.join("harness.db").to_str().unwrap()).unwrap();
    let ids = ["Alpha", "Beta", "beta", "Old"].map(|n| db::create_project(&conn, n).unwrap().id);
    db::add_project_context(&conn, &ids[0], "/code/alpha").unwrap();
    db::archive_project(&conn, &ids[3]).unwrap();
    let id = db::add_queue_item(&conn, &ids[0], "Fix it", &[], "s", false).unwrap().id;
    conn.execute("UPDATE queue_items SET state = 'queued' WHERE id = ?1", [id]).unwrap();
    (home, ids, id)
}

fn conn_in(home: &Path) -> Connection {
    db::open_existing(home.join(format!("Library/Application Support/{}/harness.db", identifier()))).unwrap()
}

#[test]
fn queue_move_takes_a_project_by_its_name_ignoring_case() {
    let (home, [_, _, _, _], id) = move_home("name");
    let conn = conn_in(&home);
    let gamma = db::create_project(&conn, "Gamma").unwrap().id;
    let said = queue_move_in(home.to_str(), &args(&[&format!("T{id}"), "GAMMA"])).unwrap();
    assert_eq!(said, format!("Moved item {id} to the bottom of Gamma's queue; it is triaged again there."));
    let it = db::queue_item(&conn, id).unwrap();
    // With no triager session, the app's queue loop starts one.
    assert_eq!((it.project_id.as_str(), it.state.as_str(), it.triager_session_id), (gamma.as_str(), "triaging", None));
    assert_eq!(db::untriaged(&conn), Ok(vec![id]));
}

#[test]
fn queue_move_takes_a_project_by_its_id() {
    let (home, [_, beta, ..], id) = move_home("id");
    assert_eq!(queue_move_in(home.to_str(), &args(&[&id.to_string(), &beta])), Ok(format!("Moved item {id} to the bottom of Beta's queue; it is triaged again there.")));
    assert_eq!(db::queue_item(&conn_in(&home), id).unwrap().project_id, beta);
}

#[test]
fn queue_move_refuses_an_item_a_worker_has() {
    let (home, [_, beta, ..], id) = move_home("working");
    conn_in(&home).execute("UPDATE queue_items SET state = 'working' WHERE id = ?1", [id]).unwrap();
    assert_eq!(queue_move_in(home.to_str(), &args(&[&id.to_string(), &beta])), Err(format!("Item {id} is working: only a queued or held item can be moved.")));
}

#[test]
fn queue_move_refuses_an_unknown_or_shared_name_and_lists_the_projects() {
    let (home, [alpha, beta, beta2, _], id) = move_home("names");
    let list = format!("{beta2}  beta\n{beta}  Beta\n{alpha}  Alpha  /code/alpha");
    let n = id.to_string();
    assert_eq!(queue_move_in(home.to_str(), &args(&[&n, "Old"])), Err(format!("No project is named Old. The projects:\n{list}")));
    assert_eq!(queue_move_in(home.to_str(), &args(&[&n, "BETA"])), Err(format!("More than one project is named BETA; name it by its id. The projects:\n{list}")));
    assert_eq!(queue_projects_in(home.to_str(), &[]), Ok(list));
}

#[test]
fn queue_move_refuses_a_missing_item_and_its_own_project() {
    let (home, [alpha, ..], id) = move_home("missing");
    assert_eq!(queue_move_in(home.to_str(), &args(&["999", "Alpha"])), Err("There is no queue item 999.".into()));
    assert_eq!(queue_move_in(home.to_str(), &args(&[&id.to_string(), &alpha])), Err(format!("Item {id} is already in Alpha.")));
}

#[test]
fn move_item_refuses_a_project_that_does_not_exist() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    assert_eq!(with_db(&db, |c| move_item(c, id, "gone", None)), Err("No project with id gone.".into()));
}

#[test]
fn queue_move_and_projects_say_how_to_use_them_and_need_home() {
    assert_eq!(queue_move(&args(&["1"])), Err("Usage: harness queue move <number> <project name or id>".into()));
    assert_eq!(queue_projects(&args(&["x"])), Err("Usage: harness queue projects".into()));
    assert_eq!(queue_move_in(Some("/h"), &args(&["x1", "a"])), Err("x1 is not a queue item number.".into()));
    assert_eq!(queue_move_in(None, &args(&["1", "a"])), Err("HOME is not set.".into()));
    assert_eq!(queue_projects_in(None, &[]), Err("HOME is not set.".into()));
}

#[test]
fn queue_move_and_projects_report_a_database_they_cannot_open_or_read() {
    let home = std::env::temp_dir().join(format!("harness-move-home-nodb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    assert!(queue_move_in(home.to_str(), &args(&["1", "a"])).unwrap_err().starts_with("Could not open"));
    assert!(queue_projects_in(home.to_str(), &[]).unwrap_err().starts_with("Could not open"));
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    std::fs::create_dir_all(&data).unwrap();
    Connection::open(data.join("harness.db")).unwrap().execute_batch("CREATE TABLE projects (x)").unwrap();
    assert!(queue_move_in(home.to_str(), &args(&["1", "a"])).unwrap_err().contains("projects"));
    assert!(queue_projects_in(home.to_str(), &[]).unwrap_err().contains("projects"));
}

#[test]
fn move_item_reports_a_database_it_cannot_read_or_write() {
    assert!(with_db(&broken_db(), |c| move_item(c, 1, "p", None)).unwrap_err().contains("projects"));
    let (db, project) = memory_db();
    let other = with_db(&db, |c| db::create_project(c, "q")).unwrap().id;
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    set_state(&db, id, "queued");
    with_db(&db, |c| c.execute_batch("CREATE TRIGGER refuse BEFORE UPDATE ON queue_items BEGIN SELECT RAISE(ABORT, 'refused'); END;").map_err(|e| e.to_string())).unwrap();
    assert_eq!(with_db(&db, |c| move_item(c, id, &other, None)), Err("Database error: refused".into()));
}
