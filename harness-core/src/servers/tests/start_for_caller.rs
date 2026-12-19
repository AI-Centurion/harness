//! `harness server` past its arguments: the app's database under a temporary home folder, the caller's pane, and the
//! folder it runs in.

use super::super::cli::start_for_caller;
use super::*;

/// A temporary home folder holding the app's database, with item `%7`'s worker in a fresh project.
fn home_with_worker(name: &str) -> (PathBuf, Connection, i64) {
    let home = scratch(name);
    let data = crate::cli::app_data(home.to_str().unwrap());
    std::fs::create_dir_all(&data).unwrap();
    let conn = db::open(data.join("harness.db")).unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let item = db::add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap();
    conn.execute(
        "UPDATE queue_items SET worker_pane = '%7' WHERE id = ?1",
        [item.id],
    )
    .unwrap();
    (home, conn, item.id)
}

fn here(dir: &Path) -> impl FnOnce() -> std::io::Result<PathBuf> + '_ {
    move || Ok(dir.to_path_buf())
}

#[test]
fn a_home_without_the_apps_database_is_refused() {
    let home = scratch("caller-no-db");
    let e = start_for_caller(
        &launch("s", "http://localhost", "true"),
        home.to_str().unwrap(),
        Some("%7".into()),
        here(&home),
    )
    .unwrap_err();
    assert!(
        e.starts_with(&format!("Could not open {}", home.display())),
        "{e}"
    );
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_command_outside_a_harness_pane_is_refused() {
    let (home, _, _) = home_with_worker("caller-no-pane");
    let e = start_for_caller(
        &launch("s", "http://localhost", "true"),
        home.to_str().unwrap(),
        None,
        here(&home),
    )
    .unwrap_err();
    assert!(e.starts_with("Not run by Harness"), "{e}");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn an_unreadable_folder_is_refused_with_its_error() {
    let (home, conn, _) = home_with_worker("caller-no-cwd");
    let gone = || Err(std::io::Error::other("the folder is gone"));
    let e = start_for_caller(
        &launch("s", "http://localhost", "true"),
        home.to_str().unwrap(),
        Some("%7".into()),
        gone,
    )
    .unwrap_err();
    assert_eq!(e, "the folder is gone");
    assert!(db::all_servers(&conn).unwrap().is_empty());
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_that_cannot_start_is_refused_with_its_error() {
    let (home, _, _) = home_with_worker("caller-no-start");
    let e = start_for_caller(
        &launch("s", "http://localhost", "true"),
        home.to_str().unwrap(),
        Some("%7".into()),
        here(&home.join("missing")),
    )
    .unwrap_err();
    assert!(e.starts_with("Could not copy"), "{e}");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn the_server_starts_for_the_callers_item_and_the_reply_says_where() {
    let (home, conn, item) = home_with_worker("caller-start");
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let reply = start_for_caller(
        &launch("site", "http://localhost:9", "exec sleep 30"),
        home.to_str().unwrap(),
        Some("%7".into()),
        here(&plain),
    )
    .unwrap();
    let servers = db::all_servers(&conn).unwrap();
    let [server] = &servers[..] else {
        panic!("{servers:?}")
    };
    assert_eq!((server.item_id, server.name.as_str()), (Some(item), "site"));
    assert_eq!(reply, started_reply(server));
    stop(&conn, &home, server).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}
