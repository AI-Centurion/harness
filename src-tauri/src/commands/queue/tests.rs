use super::*;
use rusqlite::Connection;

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
    with_db(db, |c| {
        c.execute(
            "UPDATE queue_items SET state = ?2 WHERE id = ?1",
            rusqlite::params![id, state],
        )
        .map_err(|e| e.to_string())
    })
    .unwrap();
}

#[test]
fn add_writes_a_triaging_item_with_its_trimmed_text() {
    let (db, project) = memory_db();
    let (id, session) = record_add(&db, &project, "  Fix it \n", &[], true).unwrap();
    let it = item(&db, id);
    assert_eq!(
        (
            it.state.as_str(),
            it.text.as_str(),
            it.triager_session_id.as_deref(),
            it.agent_written
        ),
        ("triaging", "Fix it", Some(session.as_str()), true)
    );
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
    assert_eq!(
        record_add(&db, &project, " \n", &[], false).unwrap_err(),
        "Write what the work is, or add an image."
    );
    assert!(with_db(&db, db::all_queue_items).unwrap().is_empty());
}

#[test]
fn add_reports_a_database_that_cannot_be_written() {
    assert!(record_add(&broken_db(), "p", "Fix it", &[], false)
        .unwrap_err()
        .contains("no such table: queue_items"));
}

#[test]
fn add_reports_an_event_that_cannot_be_written() {
    let (db, project) = memory_db();
    refuse_event(&db, "action");
    assert!(record_add(&db, &project, "Fix it", &[], false)
        .unwrap_err()
        .contains("event refused"));
}

#[test]
fn accept_moves_a_proposed_item_to_triaging() {
    let (db, project) = memory_db();
    let id = with_db(&db, |c| db::add_proposed_queue_item(c, &project, "Fix it")).unwrap();
    let session = record_accept(&db, id).unwrap();
    let it = item(&db, id);
    assert_eq!(
        (it.state.as_str(), it.triager_session_id.as_deref()),
        ("triaging", Some(session.as_str()))
    );
    assert_eq!(events(&db, id, "action"), ["accept"]);
}

#[test]
fn accept_refuses_an_item_no_longer_proposed() {
    let (db, project) = memory_db();
    let id = with_db(&db, |c| db::add_proposed_queue_item(c, &project, "Fix it")).unwrap();
    record_accept(&db, id).unwrap();
    assert_eq!(
        record_accept(&db, id).unwrap_err(),
        "This item is no longer waiting to be added."
    );
    assert_eq!(events(&db, id, "action"), ["accept"]);
}

#[test]
fn accept_reports_an_event_that_cannot_be_written() {
    let (db, project) = memory_db();
    let id = with_db(&db, |c| db::add_proposed_queue_item(c, &project, "Fix it")).unwrap();
    refuse_event(&db, "action");
    assert!(record_accept(&db, id)
        .unwrap_err()
        .contains("event refused"));
}

#[test]
fn retry_moves_a_failed_item_back_to_triaging_under_a_new_session() {
    let (db, project) = memory_db();
    let (id, first) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    with_db(&db, |c| db::fail_triage(c, id, &first, "no repo")).unwrap();
    let session = record_retry(&db, id).unwrap();
    let it = item(&db, id);
    assert_ne!(session, first);
    assert_eq!(
        (
            it.state.as_str(),
            it.triager_session_id.as_deref(),
            it.error
        ),
        ("triaging", Some(session.as_str()), None)
    );
    assert_eq!(events(&db, id, "action"), ["add", "restart"]);
}

#[test]
fn move_sends_a_queued_item_to_triage_in_its_new_project_under_a_new_session() {
    let (db, project) = memory_db();
    let other = with_db(&db, |c| db::create_project(c, "q")).unwrap().id;
    let (id, first) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    with_db(&db, |c| {
        c.execute(
            "UPDATE queue_items SET state = 'queued' WHERE id = ?1",
            [id],
        )
        .map_err(|e| e.to_string())
    })
    .unwrap();
    let session = record_move(&db, id, &other).unwrap();
    let it = item(&db, id);
    assert_ne!(session, first);
    assert_eq!(
        (
            it.project_id.as_str(),
            it.state.as_str(),
            it.triager_session_id.as_deref()
        ),
        (other.as_str(), "triaging", Some(session.as_str()))
    );
}

#[test]
fn move_refuses_an_item_a_worker_has_taken() {
    let (db, project) = memory_db();
    let other = with_db(&db, |c| db::create_project(c, "q")).unwrap().id;
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    assert_eq!(
        record_move(&db, id, &other).unwrap_err(),
        format!("Item {id} is triaging: only a queued or held item can be moved.")
    );
    assert_eq!(item(&db, id).project_id, project);
}

#[test]
fn retry_reports_a_database_that_cannot_be_written() {
    assert!(record_retry(&broken_db(), 1)
        .unwrap_err()
        .contains("no such table: queue_items"));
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
    assert_eq!(
        (
            it.state.as_str(),
            it.triager_session_id.as_deref(),
            it.note.as_deref()
        ),
        (
            "triaging",
            Some(session.as_str()),
            Some("Use the other file")
        )
    );
    assert_eq!(
        events(&db, id, "note"),
        ["Requested changes:\n\nUse the other file"]
    );
    assert_eq!(events(&db, id, "action"), ["add", "message"]);
}

#[test]
fn request_changes_without_a_note_writes_nothing() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    set_state(&db, id, "hold");
    assert_eq!(
        record_request_changes(&db, id, " \n").unwrap_err(),
        "Write what to change."
    );
    assert_eq!(item(&db, id).state, "hold");
}

#[test]
fn request_changes_reports_a_database_that_cannot_be_written() {
    assert!(
        record_request_changes(&broken_db(), 1, "Use the other file")
            .unwrap_err()
            .contains("no such table: queue_items")
    );
}

#[test]
fn request_changes_reports_a_note_that_cannot_be_written() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    refuse_event(&db, "note");
    assert!(record_request_changes(&db, id, "Use the other file")
        .unwrap_err()
        .contains("event refused"));
}

#[test]
fn request_changes_reports_an_event_that_cannot_be_written() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    // The note goes in, the action after it does not.
    refuse_event(&db, "action");
    assert!(record_request_changes(&db, id, "Use the other file")
        .unwrap_err()
        .contains("event refused"));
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
    assert_eq!(
        start_or_fail(&db, id, &session, || Err(
            "The repository is not there.".into()
        )),
        Ok(())
    );
    let it = item(&db, id);
    assert_eq!(
        (it.state.as_str(), it.error.as_deref()),
        ("failed", Some("The repository is not there."))
    );
}

#[test]
fn a_failed_start_leaves_an_item_a_later_run_has_taken() {
    let (db, project) = memory_db();
    let (id, old) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    let new = record_retry(&db, id).unwrap();
    assert_eq!(
        start_or_fail(&db, id, &old, || Err("The repository is not there.".into())),
        Ok(())
    );
    let it = item(&db, id);
    assert_eq!(
        (
            it.state.as_str(),
            it.triager_session_id.as_deref(),
            it.error
        ),
        ("triaging", Some(new.as_str()), None)
    );
}

#[test]
fn a_failure_that_cannot_be_recorded_is_returned_for_the_log() {
    let started = start_or_fail(&broken_db(), 7, "s", || {
        Err("The repository is not there.".into())
    });
    assert!(started
        .as_ref()
        .unwrap_err()
        .contains("no such table: queue_items"));
    assert_eq!(
        describe_failed_start(7, started).unwrap(),
        "queue: item 7: Database error: no such table: queue_items"
    );
}

#[test]
fn a_start_that_worked_logs_nothing() {
    assert_eq!(describe_failed_start(7, Ok(())), None);
}

// write_then_triage: the button returns once the writes are done, and starts the triager only when they worked.

/// Runs `write_then_triage` with no app; the item and session `start` was given, if it ran.
fn run_button(
    write: impl FnOnce(&()) -> Result<(i64, String), String> + Send + 'static,
) -> (Result<(), String>, Option<(i64, String)>) {
    let started = std::sync::Arc::new(std::sync::Mutex::new(None));
    let record = started.clone();
    let result =
        tauri::async_runtime::block_on(write_then_triage((), write, move |_, id, session| {
            *record.lock().unwrap() = Some((id, session))
        }));
    let started = started.lock().unwrap().take();
    (result, started)
}

#[test]
fn a_button_whose_writes_worked_starts_the_triager_of_its_item() {
    assert_eq!(
        run_button(|_| Ok((7, "s".into()))),
        (Ok(()), Some((7, "s".to_string())))
    );
}

#[test]
fn a_button_whose_check_fails_returns_the_error_and_starts_nothing() {
    assert_eq!(
        run_button(|_| Err("Write what to change.".into())),
        (Err("Write what to change.".to_string()), None)
    );
}

#[test]
fn a_button_whose_writes_panic_returns_an_error_and_starts_nothing() {
    let (result, started) = run_button(|_| panic!("lost the database"));
    assert!(result.unwrap_err().contains("panic"));
    assert_eq!(started, None);
}

#[test]
fn move_item_refuses_a_project_that_does_not_exist() {
    let (db, project) = memory_db();
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    assert_eq!(
        with_db(&db, |c| queue::move_item(c, id, "gone", None)),
        Err("No project with id gone.".into())
    );
}

#[test]
fn move_item_reports_a_database_it_cannot_read_or_write() {
    assert!(with_db(&broken_db(), |c| queue::move_item(c, 1, "p", None))
        .unwrap_err()
        .contains("projects"));
    let (db, project) = memory_db();
    let other = with_db(&db, |c| db::create_project(c, "q")).unwrap().id;
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    set_state(&db, id, "queued");
    with_db(&db, |c| c.execute_batch("CREATE TRIGGER refuse BEFORE UPDATE ON queue_items BEGIN SELECT RAISE(ABORT, 'refused'); END;").map_err(|e| e.to_string())).unwrap();
    assert_eq!(
        with_db(&db, |c| queue::move_item(c, id, &other, None)),
        Err("Database error: refused".into())
    );
}

// record_brief_edit: the user's own brief, saved before its triager starts.

/// A brief file path in a folder of its own that does not exist yet; removed with the folder when the test ends.
struct BriefFile(std::path::PathBuf);

impl BriefFile {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("harness-brief-{name}-{}", uuid::Uuid::new_v4()));
        BriefFile(dir.join("7.md"))
    }
    fn read(&self) -> String {
        std::fs::read_to_string(&self.0).unwrap()
    }
}

impl Drop for BriefFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

/// A queued item whose brief file at `file` holds `old`; its id.
fn queued_with_brief(db: &Db, project: &str, file: &BriefFile, old: &str) -> i64 {
    let (id, _) = record_add(db, project, "Fix it", &[], false).unwrap();
    set_state(db, id, "queued");
    std::fs::create_dir_all(file.0.parent().unwrap()).unwrap();
    std::fs::write(&file.0, old).unwrap();
    id
}

#[test]
fn a_brief_edit_saves_the_text_and_sends_the_item_to_triage_marked_edited() {
    let (db, project) = memory_db();
    let file = BriefFile::new("edit");
    let id = queued_with_brief(&db, &project, &file, "## Approach\nOld plan\n");
    let session = record_brief_edit(&db, &file.0, id, "  ## Approach\nNew plan \n").unwrap();
    let it = item(&db, id);
    assert_eq!(
        (
            it.state.as_str(),
            it.triager_session_id.as_deref(),
            it.brief_edited
        ),
        ("triaging", Some(session.as_str()), true)
    );
    assert_eq!(file.read(), "## Approach\nNew plan\n");
    assert_eq!(
        events(&db, id, "note"),
        ["Brief before it was edited:\n\n## Approach\nOld plan"]
    );
    assert_eq!(events(&db, id, "action"), ["add", "edited brief"]);
}

#[test]
fn a_brief_edit_makes_the_folder_of_a_first_brief() {
    let (db, project) = memory_db();
    let file = BriefFile::new("first");
    let (id, _) = record_add(&db, &project, "Fix it", &[], false).unwrap();
    set_state(&db, id, "failed");
    record_brief_edit(&db, &file.0, id, "Plan").unwrap();
    assert_eq!(file.read(), "Plan\n");
    assert_eq!(events(&db, id, "note"), ["Brief before it was edited:\n\n"]);
}

#[test]
fn an_empty_brief_edit_writes_nothing() {
    let (db, project) = memory_db();
    let file = BriefFile::new("empty");
    let id = queued_with_brief(&db, &project, &file, "Old plan");
    assert_eq!(
        record_brief_edit(&db, &file.0, id, " \n").unwrap_err(),
        "Write the ticket."
    );
    assert_eq!(
        (item(&db, id).state.as_str(), file.read().as_str()),
        ("queued", "Old plan")
    );
    assert_eq!(events(&db, id, "action"), ["add"]);
}

#[test]
fn a_brief_edit_refuses_an_item_a_worker_has_taken() {
    let (db, project) = memory_db();
    let file = BriefFile::new("taken");
    let id = queued_with_brief(&db, &project, &file, "Old plan");
    set_state(&db, id, "working");
    let refused = record_brief_edit(&db, &file.0, id, "New plan").unwrap_err();
    assert_eq!(
        refused,
        format!(
            "Task {id} has been taken by a worker, so its ticket can't change. Add a note instead."
        )
    );
    let it = item(&db, id);
    assert_eq!(
        (it.state.as_str(), it.brief_edited, file.read().as_str()),
        ("working", false, "Old plan")
    );
    assert_eq!(events(&db, id, "note"), Vec::<String>::new());
}

#[test]
fn a_brief_that_cannot_be_saved_leaves_the_item_as_it_was() {
    let (db, project) = memory_db();
    let file = BriefFile::new("unsaved");
    let id = queued_with_brief(&db, &project, &file, "Old plan");
    // A folder where the file should be: the write fails.
    std::fs::remove_file(&file.0).unwrap();
    std::fs::create_dir(&file.0).unwrap();
    assert!(record_brief_edit(&db, &file.0, id, "New plan")
        .unwrap_err()
        .starts_with("Could not save the ticket: "));
    let it = item(&db, id);
    assert_eq!((it.state.as_str(), it.brief_edited), ("queued", false));
}

#[test]
fn a_brief_edit_reports_a_database_that_cannot_be_written() {
    let file = BriefFile::new("broken");
    assert!(record_brief_edit(&broken_db(), &file.0, 1, "Plan")
        .unwrap_err()
        .contains("no such table: queue_items"));
}

#[test]
fn a_brief_edit_reports_a_note_or_event_that_cannot_be_written() {
    for kind in ["note", "action"] {
        let (db, project) = memory_db();
        let file = BriefFile::new(kind);
        let id = queued_with_brief(&db, &project, &file, "Old plan");
        refuse_event(&db, kind);
        assert!(
            record_brief_edit(&db, &file.0, id, "New plan")
                .unwrap_err()
                .contains("event refused"),
            "{kind}"
        );
    }
}
