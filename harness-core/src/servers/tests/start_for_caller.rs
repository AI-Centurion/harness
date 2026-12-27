//! `harness server` and `harness server stop` past their arguments: the app's database under a temporary home folder, the caller's pane, and the
//! folder it runs in.

use super::super::cli::{start_for_caller, stop_for_caller};
use super::*;

/// A temporary home folder holding the app's database, with item `%7`'s worker in a fresh project.
fn home_with_worker(name: &str) -> (PathBuf, Connection, i64) {
    let home = scratch(name);
    let data = crate::cli::app_data(home.to_str().unwrap());
    std::fs::create_dir_all(&data).unwrap();
    let conn = db::open(data.join("harness.db")).unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let item = db::add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap();
    conn.execute("UPDATE queue_items SET worker_pane = '%7' WHERE id = ?1", [item.id]).unwrap();
    (home, conn, item.id)
}

fn here(dir: &Path) -> impl FnOnce() -> std::io::Result<PathBuf> + '_ {
    move || Ok(dir.to_path_buf())
}

/// An opener for a start that must not open the browser.
fn unopened(url: &str) {
    panic!("opened {url}");
}

/// Starts `launch` from `dir` as item `%7`'s worker under `home`, and gives the address it opened, if any.
fn opened_by(home: &Path, launch: &Launch, dir: &Path) -> Option<String> {
    let mut opened = None;
    start_for_caller(launch, home.to_str().unwrap(), Some("%7".into()), here(dir), |url| opened = Some(url.to_string())).unwrap();
    opened
}

#[test]
fn a_home_without_the_apps_database_is_refused() {
    let home = scratch("caller-no-db");
    let e = start_for_caller(&launch("s", "http://localhost", "true"), home.to_str().unwrap(), Some("%7".into()), here(&home), unopened).unwrap_err();
    assert!(e.starts_with(&format!("Could not open {}", home.display())), "{e}");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_command_outside_a_harness_pane_is_refused() {
    let (home, _, _) = home_with_worker("caller-no-pane");
    let e = start_for_caller(&launch("s", "http://localhost", "true"), home.to_str().unwrap(), None, here(&home), unopened).unwrap_err();
    assert!(e.starts_with("Not run by Harness"), "{e}");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn an_unreadable_folder_is_refused_with_its_error() {
    let (home, conn, _) = home_with_worker("caller-no-cwd");
    let gone = || Err(std::io::Error::other("the folder is gone"));
    let e = start_for_caller(&launch("s", "http://localhost", "true"), home.to_str().unwrap(), Some("%7".into()), gone, unopened).unwrap_err();
    assert_eq!(e, "the folder is gone");
    assert!(db::all_servers(&conn).unwrap().is_empty());
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_that_cannot_start_is_refused_with_its_error() {
    let (home, _, _) = home_with_worker("caller-no-start");
    let e = start_for_caller(&launch("s", "http://localhost", "true"), home.to_str().unwrap(), Some("%7".into()), here(&home.join("missing")), unopened).unwrap_err();
    assert!(e.starts_with("Could not copy"), "{e}");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn the_server_starts_for_the_callers_item_and_the_reply_says_where() {
    let (home, conn, item) = home_with_worker("caller-start");
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let reply = start_for_caller(&launch("site", "http://localhost:9", "exec sleep 30"), home.to_str().unwrap(), Some("%7".into()), here(&plain), |_| ()).unwrap();
    let mut servers = db::all_servers(&conn).unwrap();
    let (Some(server), true) = (servers.pop(), servers.is_empty()) else { panic!("{servers:?}") };
    assert_eq!((server.item_id, server.name.as_str()), (Some(item), "site"));
    stop(&conn, &home, &server).unwrap();
    assert_eq!(reply, started_reply(&Started { server, opens_browser: true }));
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_user_facing_server_opens_on_its_first_start_and_after_it_ended_but_not_on_a_restart() {
    let (home, conn, _) = home_with_worker("caller-open");
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let site = |command| launch("site", "http://localhost:9", command);
    assert_eq!(opened_by(&home, &site("exec sleep 30"), &plain).as_deref(), Some("http://localhost:9"));
    assert_eq!(opened_by(&home, &site("true"), &plain), None);
    wait_to_end(db::all_servers(&conn).unwrap()[0].pid);
    assert_eq!(opened_by(&home, &site("exec sleep 30"), &plain).as_deref(), Some("http://localhost:9"));
    stop(&conn, &home, &db::all_servers(&conn).unwrap()[0]).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_that_is_not_user_facing_never_opens() {
    let (home, conn, _) = home_with_worker("caller-private");
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let private = Launch { user_facing: false, ..launch("own", "http://localhost:9", "exec sleep 30") };
    assert_eq!(opened_by(&home, &private, &plain), None);
    assert_eq!(opened_by(&home, &private, &plain), None);
    stop(&conn, &home, &db::all_servers(&conn).unwrap()[0]).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_that_exits_while_waited_for_fails_with_its_log() {
    let (home, conn, _) = home_with_worker("caller-wait");
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    // Port 9 (discard) has no web server.
    let waiting = Launch { wait: true, user_facing: false, ..launch("own", "http://localhost:9", "echo no such script; exit 1") };
    let e = start_for_caller(&waiting, home.to_str().unwrap(), Some("%7".into()), here(&plain), unopened).unwrap_err();
    assert!(e.starts_with("own exited before") && e.ends_with("no such script"), "{e}");
    stop(&conn, &home, &db::all_servers(&conn).unwrap()[0]).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_on_a_github_runner_is_not_stopped_from_this_mac_and_an_unknown_one_is_named() {
    let (home, conn, item) = home_with_worker("caller-stop");
    let stop = |name| stop_for_caller(name, home.to_str().unwrap(), Some("%7".into())).unwrap_err();
    assert_eq!(stop("web"), "No server is called web. This project has no servers.");
    let project = db::queue_item(&conn, item).unwrap().project_id;
    let run = db::ListingRun { project: &project, item, branch: None, run_id: "run", proxy_port: 4000 };
    let web = db::RunnerServer { name: "web".into(), address: "http://localhost:5173".into(), path: "/".into(), running: true };
    db::save_runner_servers(&conn, &run, &[web]).unwrap();
    assert!(stop("web").starts_with("web runs on a GitHub runner."));
    assert_eq!(stop("other"), "No server is called other. This project's servers: web.");
    std::fs::remove_dir_all(&home).unwrap();
}
