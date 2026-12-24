use super::*;

/// A home folder holding the app's database with project "Alpha", the project's id, and a new item in it with `text`.
fn home_with_item(label: &str, text: &str) -> (std::path::PathBuf, Connection, i64) {
    let home = std::env::temp_dir().join(format!("harness-item-show-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(app_data(home.to_str().unwrap()).join("queue-briefs")).unwrap();
    let conn = db::open(app_data(home.to_str().unwrap()).join("harness.db")).unwrap();
    let project = db::create_project(&conn, "Alpha").unwrap();
    let id = db::add_queue_item(&conn, &project.id, text, &["/images/a.png".to_string()], "triage-1", false).unwrap().id;
    (home, conn, id)
}

fn shown(home: &Path, words: &[&str]) -> Result<String, String> {
    item_show_in(home.to_str(), &words.iter().map(|w| w.to_string()).collect::<Vec<_>>())
}

fn write_session(home: &Path, id: &str, said: &str) {
    let dir = home.join(".claude/projects/-code-alpha");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{id}.jsonl")), format!(r#"{{"type":"user","message":{{"content":"{said}"}}}}"#)).unwrap();
}

#[test]
fn a_live_item_is_shown_with_its_brief_and_pull_request() {
    let (home, conn, id) = home_with_item("live", "Fix the login\nIt fails on Safari.");
    conn.execute("UPDATE queue_items SET state = 'working', branch = 'fix-login', pr_number = 7, pr_url = 'https://github.com/o/r/pull/7' WHERE id = ?1", [id]).unwrap();
    std::fs::write(brief_path(home.to_str().unwrap(), id), "- [ ] Change the cookie\n").unwrap();
    let created = db::queue_item(&conn, id).unwrap().created_at;
    assert_eq!(
        shown(&home, &[&format!("#{id}")]).unwrap(),
        format!(
            "Item {id}: Fix the login\nProject: Alpha\nState: working\nCreated: {created}\nBranch: fix-login\nPull request: #7 https://github.com/o/r/pull/7\n\n\
             # Text\n\nFix the login\nIt fails on Safari.\nImage: /images/a.png\n\n# Brief\n\n- [ ] Change the cookie\n\n# Report\n\nNone."
        )
    );
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn an_archived_item_of_an_archived_project_is_shown_with_its_report_and_history() {
    let (home, conn, id) = home_with_item("archived", "Old work");
    let other = db::create_project(&conn, "Beta").unwrap();
    conn.execute("UPDATE queue_items SET project_id = ?1, state = 'review' WHERE id = ?2", rusqlite::params![other.id, id]).unwrap();
    db::save_report(&conn, id, "done\n#7").unwrap();
    db::rename_queue_item(&conn, id, "New title").unwrap();
    db::archive_queue_item(&conn, id, false).unwrap();
    db::archive_project(&conn, &other.id).unwrap();
    let text = shown(&home, &[&id.to_string(), "--history"]).unwrap();
    for part in [&format!("Item {id}: New title\nProject: Beta\nState: archived ")[..], ", was review", "Pull request: none", "# Brief\n\nNone: Harness deletes", "# Report\n\ndone\n#7", "Renamed. It was titled: Old work"] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(!text.contains("# Transcript"), "{text}");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn every_session_is_shown_and_one_whose_file_is_gone_says_so() {
    let (home, conn, id) = home_with_item("transcript", "Talk");
    conn.execute("UPDATE queue_items SET state = 'talking', worker_session_id = 'now' WHERE id = ?1", [id]).unwrap();
    for session in ["first", "gone"] {
        db::save_usage(&conn, id, "conversation", session, &Default::default()).unwrap();
    }
    write_session(&home, "first", "Hello");
    write_session(&home, "now", "Hello again");
    let text = shown(&home, &["--transcript", &id.to_string()]).unwrap();
    assert!(text.starts_with(&format!("Conversation {id}: Talk\n")), "{text}");
    let at = |part: &str| text.find(part).unwrap_or_else(|| panic!("{part} in {text}"));
    assert!(at("# Transcript of conversation session first") < at("## User\n\nHello\n"), "{text}");
    assert!(at("# Transcript of conversation session gone\n\nIts session file is gone") < at("# Transcript of triager session triage-1"), "{text}");
    assert!(at("# Transcript of conversation session now") < at("Hello again"), "{text}");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn wrong_arguments_and_an_unknown_number_say_what_to_do() {
    let (home, _, _) = home_with_item("wrong", "x");
    for words in [&[][..], &["--history"], &["1", "2"], &["1", "--all"]] {
        assert_eq!(shown(&home, words), Err(crate::usage("item show")));
    }
    assert_eq!(shown(&home, &["x"]), Err("x is not a queue item number.".into()));
    assert!(shown(&home, &["99"]).unwrap_err().starts_with("There is no queue item or conversation 99. Check the number"));
    assert_eq!(item_show_in(None, &["1".into()]), Err("HOME is not set.".into()));
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn an_older_database_is_neither_migrated_nor_read() {
    let (home, conn, id) = home_with_item("older", "x");
    conn.pragma_update(None, "user_version", 3).unwrap();
    let error = shown(&home, &[&id.to_string()]).unwrap_err();
    assert!(error.contains("from an older version of Harness. Start Harness"), "{error}");
    assert_eq!(conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap(), 3);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn the_connection_cannot_write() {
    let (home, _, id) = home_with_item("read-only", "x");
    let conn = db::open_read_only(app_data(home.to_str().unwrap()).join("harness.db")).unwrap();
    assert!(db::touch_queue_item(&conn, id).unwrap_err().contains("readonly"));
    std::fs::remove_dir_all(&home).unwrap();
}
