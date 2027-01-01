//! Which repositories comment threads come from, and which folder a reply is posted from, with real git repositories.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;

use super::*;

fn memory_db() -> Db {
    Mutex::new(db::open(":memory:").unwrap())
}

/// A new git repository whose `origin` is `remote`, or with no `origin` when `remote` is empty.
fn repository(remote: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-comment-sources-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&dir).status().unwrap().success());
    git(&["init", "-q"]);
    if !remote.is_empty() {
        git(&["remote", "add", "origin", remote]);
    }
    dir
}

/// A project named `name` with folders `folders`; gives its id.
fn project(db: &Db, name: &str, folders: &[&PathBuf]) -> String {
    let conn = db.lock().unwrap();
    let project = db::create_project(&conn, name).unwrap();
    for folder in folders {
        db::add_project_context(&conn, &project.id, &folder.display().to_string()).unwrap();
    }
    project.id
}

fn thread(project: &str, place: &str) -> CommentThread {
    CommentThread {
        id: 1,
        source: db::GITHUB.into(),
        place: place.into(),
        item: "7".into(),
        kind: "issue".into(),
        title: "Crash".into(),
        url: "u".into(),
        project: project.into(),
        unread: 0,
        read_at: None,
        last_comment_at: None,
    }
}

#[test]
fn github_is_not_connected_while_no_project_has_a_github_repository() {
    let db = memory_db();
    project(&db, "Notes", &[&repository("")]);
    assert_eq!(github(&db, Some("2026-03-01T10:00:00.000Z")).unwrap(), None);
}

#[test]
fn githubs_first_look_finds_nothing_and_each_repository_keeps_its_first_project_and_folder() {
    let db = memory_db();
    let app = repository("https://github.com/Acme/App.git");
    project(&db, "Listed second", &[&repository("git@github.com:acme/app.git")]);
    let first = project(&db, "Listed first", &[&repository(""), &app]);
    assert_eq!(github(&db, None).unwrap(), Some(vec![]));
    let repos = repositories(&db).unwrap();
    assert_eq!(repos.into_iter().collect::<Vec<_>>(), [("acme/app".to_string(), (first, app))]);
}

#[test]
fn a_reply_goes_from_a_folder_of_the_threads_own_project_first_else_of_another() {
    let db = memory_db();
    let other = repository("https://github.com/acme/app.git");
    let own = repository("https://github.com/acme/app.git");
    let id = project(&db, "Own", &[&repository("https://github.com/acme/web.git"), &own]);
    project(&db, "Other, listed first", &[&other]);
    assert_eq!(folder_of(&db, &thread(&id, "Acme/App")).unwrap(), own);
    assert_eq!(folder_of(&db, &thread("gone", "acme/app")).unwrap(), other);
    assert_eq!(
        folder_of(&db, &thread(&id, "acme/api")).unwrap_err(),
        "No project folder holds acme/api, so the reply cannot be posted."
    );
}

#[test]
fn an_archived_project_is_not_searched_but_a_reply_can_still_go_from_its_folder() {
    let db = memory_db();
    let app = repository("https://github.com/acme/app.git");
    let id = project(&db, "Archived", &[&app]);
    db::archive_project(&db.lock().unwrap(), &id).unwrap();
    assert!(repositories(&db).unwrap().is_empty());
    assert_eq!(folder_of(&db, &thread(&id, "acme/app")).unwrap(), app);
}
