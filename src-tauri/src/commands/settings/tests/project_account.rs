//! Putting a project on an account or on Automatic.

use super::*;

// set_project_account

/// What `set_project_account_in` handed to `apply`: the project's account and Automatic switch.
type Applied = Option<(Option<String>, bool)>;

/// Runs `set_project_account_in` with an `apply` that records the project and runs the save on the database.
fn set_account(db: &Db, id: &str, account: &str) -> (Result<(), String>, Applied) {
    let mut applied = None;
    let result = set_project_account_in(db, id.into(), account.into(), |p, save| {
        applied = Some((p.account.clone(), p.automatic));
        with_db(db, save)
    });
    (result, applied)
}

/// A database with one project and the saved account `work`; returns it and the project's id.
fn with_project() -> (Db, String) {
    let c = memory_db();
    let id = db::create_project(&c, "P").unwrap().id;
    set(&c, &[("claude_accounts", r#"["work"]"#)]);
    (Mutex::new(c), id)
}

#[test]
fn set_project_account_puts_the_project_on_automatic() {
    let (db, id) = with_project();
    db::set_setting(&db.lock().unwrap(), &db::account_key(&id), "work").unwrap();
    let (result, applied) = set_account(&db, &id, accounts::AUTO);
    assert_eq!(result, Ok(()));
    // The saved account stays, for when Automatic is turned off.
    assert_eq!(applied, Some((Some("work".into()), true)));
    let c = db.lock().unwrap();
    assert_eq!(setting(&c, &db::automatic_key(&id)).as_deref(), Some("1"));
    assert_eq!(setting(&c, &db::account_key(&id)).as_deref(), Some("work"));
}

#[test]
fn set_project_account_puts_the_project_on_a_saved_account() {
    let (db, id) = with_project();
    let (result, applied) = set_account(&db, &id, "work");
    assert_eq!(result, Ok(()));
    assert_eq!(applied, Some((Some("work".into()), false)));
    let c = db.lock().unwrap();
    assert_eq!(setting(&c, &db::automatic_key(&id)).as_deref(), Some("0"));
    assert_eq!(setting(&c, &db::account_key(&id)).as_deref(), Some("work"));
}

#[test]
fn set_project_account_puts_the_project_on_the_main_login() {
    let (db, id) = with_project();
    db::set_setting(&db.lock().unwrap(), &db::account_key(&id), "work").unwrap();
    let (result, applied) = set_account(&db, &id, "");
    assert_eq!(result, Ok(()));
    assert_eq!(applied, Some((None, false)));
    let c = db.lock().unwrap();
    assert_eq!(setting(&c, &db::automatic_key(&id)).as_deref(), Some("0"));
    assert_eq!(setting(&c, &db::account_key(&id)).as_deref(), Some(""));
}

#[test]
fn set_project_account_finds_an_archived_project() {
    let (db, id) = with_project();
    db::archive_project(&db.lock().unwrap(), &id).unwrap();
    let (result, applied) = set_account(&db, &id, "work");
    assert_eq!(result, Ok(()));
    assert_eq!(applied, Some((Some("work".into()), false)));
}

#[test]
fn set_project_account_refuses_an_account_not_saved() {
    let (db, id) = with_project();
    let (result, applied) = set_account(&db, &id, "home");
    assert_eq!(
        result.err().unwrap(),
        "There is no saved account named home."
    );
    assert_eq!(applied, None);
    assert_eq!(setting(&db.lock().unwrap(), &db::automatic_key(&id)), None);
}

#[test]
fn set_project_account_refuses_an_unknown_project() {
    let (db, _) = with_project();
    let (result, applied) = set_account(&db, "nope", "work");
    assert_eq!(result.err().unwrap(), "No project with id nope.");
    assert_eq!(applied, None);
}

#[test]
fn set_project_account_leaves_the_project_as_it_was_when_apply_fails() {
    let (db, id) = with_project();
    let result =
        set_project_account_in(
            &db,
            id.clone(),
            "work".into(),
            |_, _| Err("no token".into()),
        );
    assert_eq!(result.err().unwrap(), "no token");
    assert_eq!(setting(&db.lock().unwrap(), &db::automatic_key(&id)), None);
}

#[test]
fn set_project_account_fails_when_the_database_cannot_be_read() {
    let db = Mutex::new(Connection::open_in_memory().unwrap());
    assert_eq!(
        set_account(&db, "x", "work").0.err().unwrap(),
        "Database error: no such table: settings"
    );
    assert_eq!(
        set_account(&db, "x", "").0.err().unwrap(),
        "Database error: no such table: projects"
    );
}
