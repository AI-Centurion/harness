use std::collections::HashMap;
use std::sync::Mutex;

use super::*;

const TODAY: &str = "2026-12-30";

fn memory_db() -> Db {
    Mutex::new(db::open(":memory:").unwrap())
}

/// A fresh home folder for test `name`, holding the checkout `app` of `o/app` and one working tree's cargo build folder
/// for it. Returns the home, the checkout and the build folder.
fn home_with_build_folder(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let home = std::env::temp_dir().join(format!("harness-command-costs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let checkout = home.join("app");
    std::fs::create_dir_all(&checkout).unwrap();
    for args in [&["init", "-q"][..], &["remote", "add", "origin", "https://github.com/o/app.git"]] {
        git::run("git", &checkout, args).unwrap();
    }
    let cargo = git::caches_root(&home).join("wt-1").join(git::folder_key(&git::real(&checkout))).join("cargo-target");
    std::fs::create_dir_all(&cargo).unwrap();
    std::fs::write(cargo.join("file"), vec![1; 50_000]).unwrap();
    (home, checkout, cargo)
}

/// Adds project `name` with folder `checkout`; returns its id.
fn project(db: &Db, name: &str, checkout: &Path) -> String {
    let c = db.lock().unwrap();
    let p = db::create_project(&c, name).unwrap();
    db::add_project_context(&c, &p.id, checkout.to_str().unwrap()).unwrap();
    p.id
}

/// The folders measured, with their repositories.
fn measured(db: &Db) -> Vec<(String, Option<String>)> {
    let c = db.lock().unwrap();
    let mut rows = c.prepare("SELECT folder, repository FROM folder_sizes ORDER BY id").unwrap();
    rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
}

fn last_measured(db: &Db) -> Option<String> {
    db::get_setting(&db.lock().unwrap(), LAST_MEASURED).unwrap()
}

/// The texts of the queue items.
fn items(db: &Db) -> Vec<String> {
    db::all_queue_items(&db.lock().unwrap()).unwrap().into_iter().map(|i| i.text).collect()
}

/// Records a run of `command` in `o/app` that wrote 3 GB, started `hours_ago` hours ago.
fn heavy_run(db: &Db, command: &str, hours_ago: i64) {
    let started_ms = usage::now_ms() as i64 - hours_ago * 3_600_000;
    db.lock()
        .unwrap()
        .execute(
            "INSERT INTO command_runs (command, folder, repository, is_check_step, started_at, seconds, written_bytes)
             VALUES (?1, '/r/app', 'o/app', 0, strftime('%Y-%m-%dT%H:%M:%fZ', ?2 / 1000.0, 'unixepoch'), 60, 3000000000)",
            rusqlite::params![command, started_ms],
        )
        .unwrap();
}

fn on_github(_: &str) -> Option<RepositoryOnGithub> {
    Some(RepositoryOnGithub { runner_cores: 4, step_times: HashMap::new() })
}

fn not_on_github(_: &str) -> Option<RepositoryOnGithub> {
    None
}

fn at(hour: i32) -> Option<(String, i32)> {
    Some((TODAY.to_string(), hour))
}

#[test]
fn nothing_is_measured_without_the_local_time() {
    let (home, checkout, _) = home_with_build_folder("no-time");
    let db = memory_db();
    project(&db, "app", &checkout);
    assert_eq!(run_nightly(&db, &home, None, &on_github), Ok(()));
    assert_eq!(measured(&db), []);
    assert_eq!(last_measured(&db), None);
}

#[test]
fn nothing_is_measured_outside_the_maintenance_hour() {
    let (home, checkout, _) = home_with_build_folder("other-hour");
    let db = memory_db();
    project(&db, "app", &checkout);
    for hour in [2, 4] {
        assert_eq!(run_nightly(&db, &home, at(hour), &on_github), Ok(()));
    }
    assert_eq!(measured(&db), []);
    assert_eq!(last_measured(&db), None);
}

#[test]
fn at_3_am_the_build_folders_are_measured_once_a_day() {
    let (home, checkout, cargo) = home_with_build_folder("once");
    let db = memory_db();
    project(&db, "app", &checkout);
    assert_eq!(run_nightly(&db, &home, at(3), &not_on_github), Ok(()));
    let once = vec![(cargo.to_string_lossy().into_owned(), Some("o/app".to_string()))];
    assert_eq!(measured(&db), once);
    assert_eq!(last_measured(&db).as_deref(), Some(TODAY));
    assert_eq!(run_nightly(&db, &home, at(3), &not_on_github), Ok(()));
    assert_eq!(measured(&db), once);
    assert_eq!(items(&db), Vec::<String>::new());
}

#[test]
fn an_archived_projects_folder_names_no_build_folders_repository() {
    let (home, checkout, cargo) = home_with_build_folder("archived");
    let db = memory_db();
    let id = project(&db, "app", &checkout);
    db::archive_project(&db.lock().unwrap(), &id).unwrap();
    assert_eq!(run_nightly(&db, &home, at(3), &not_on_github), Ok(()));
    assert_eq!(measured(&db), [(cargo.to_string_lossy().into_owned(), None)]);
}

#[test]
fn the_last_days_heavy_commands_are_proposed_for_github() {
    let (home, checkout, _) = home_with_build_folder("propose");
    let db = memory_db();
    project(&db, "app", &checkout);
    heavy_run(&db, "cargo test", 1);
    heavy_run(&db, "npm test", 30);
    assert_eq!(run_nightly(&db, &home, at(3), &on_github), Ok(()));
    let items = items(&db);
    assert_eq!(items.len(), 1, "{items:?}");
    assert!(items[0].starts_with("Run o/app's cargo test on GitHub instead of this Mac\n\n"), "{}", items[0]);
}

#[test]
fn a_repository_github_does_not_show_gets_no_proposal() {
    let (home, checkout, _) = home_with_build_folder("not-on-github");
    let db = memory_db();
    project(&db, "app", &checkout);
    heavy_run(&db, "cargo test", 1);
    assert_eq!(run_nightly(&db, &home, at(3), &not_on_github), Ok(()));
    assert_eq!(items(&db), Vec::<String>::new());
}

#[test]
fn the_errors_of_the_database_are_returned() {
    let (home, _, _) = home_with_build_folder("errors");
    for (table, error) in [("settings", "no such table: settings"), ("folder_sizes", "no such table: folder_sizes")] {
        let db = memory_db();
        db.lock().unwrap().execute(&format!("DROP TABLE {table}"), []).unwrap();
        let result = run_nightly(&db, &home, at(3), &on_github);
        assert!(result.as_ref().is_err_and(|e| e.contains(error)), "{table}: {result:?}");
    }
}
