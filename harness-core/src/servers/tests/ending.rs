//! Stopping servers whose work has ended: an agent's own once its agent ends, a user-facing one once its item is archived.

use super::*;
use crate::{with_db, Db};

/// A database holding project `p`'s agent servers `live` (item 1) and `ended` (item 2), both with process id 0, which
/// never runs, and `ended`'s folder at `folder`.
fn db_with_agent_servers(folder: &Path) -> (Db, i64, i64) {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let live = add(&conn, &p.id, "live", 1, false, Path::new("/f"));
    let ended = add(&conn, &p.id, "ended", 2, false, folder);
    (Mutex::new(conn), live, ended)
}

/// Adds server `name` of `project` for `item`, with process id 0, which never runs, and gives its id.
fn add(conn: &rusqlite::Connection, project: &str, name: &str, item: i64, user_facing: bool, folder: &Path) -> i64 {
    let new = db::NewServer { project, item, name, url: "http://localhost", user_facing, pid: 0, folder: folder.to_str().unwrap(), branch: None, database: None };
    db::add_server(conn, &new).unwrap().id
}

fn server_ids(db: &Db) -> Vec<i64> {
    db::all_servers(&db.lock().unwrap()).unwrap().iter().map(|s| s.id).collect()
}

#[test]
fn with_every_agent_live_nothing_stops_and_home_is_not_asked() {
    let (db, live, ended) = db_with_agent_servers(Path::new("/f"));
    stop_ended_servers(&db, || panic!("home asked for"), |_| true).unwrap();
    assert_eq!(server_ids(&db), [live, ended]);
}

#[test]
fn a_server_whose_agent_ended_loses_its_folder_and_row() {
    let home = scratch("agent-stop");
    let folder = servers_root(&home).join("p/ended");
    std::fs::create_dir_all(folder.join("tree")).unwrap();
    let (db, live, _) = db_with_agent_servers(&folder);
    stop_ended_servers(&db, || Ok(home.clone()), |item| item == 1).unwrap();
    assert!(!folder.exists());
    assert_eq!(server_ids(&db), [live]);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn without_a_home_folder_nothing_stops() {
    let (db, live, ended) = db_with_agent_servers(Path::new("/f"));
    assert_eq!(stop_ended_servers(&db, || Err("no home".into()), |item| item == 1).unwrap_err(), "no home");
    assert_eq!(server_ids(&db), [live, ended]);
}

#[test]
fn a_folder_outside_the_servers_root_keeps_its_row_and_the_other_servers_still_stop() {
    let home = scratch("agent-outside");
    let (db, live, ended) = db_with_agent_servers(&home);
    let other = servers_root(&home).join("p/other");
    std::fs::create_dir_all(&other).unwrap();
    let project = db::list_projects(&db.lock().unwrap(), true).unwrap()[0].id.clone();
    add(&db.lock().unwrap(), &project, "other", 3, false, &other);
    let e = stop_ended_servers(&db, || Ok(home.clone()), |item| item == 1).unwrap_err();
    assert!(e.contains("is not a server's folder"), "{e}");
    assert!(home.exists());
    assert!(!other.exists());
    assert_eq!(server_ids(&db), [live, ended]);
    std::fs::remove_dir_all(&home).unwrap();
}

/// A database holding project `p`'s items `done` and `open`, with `done`'s user-facing server `preview` and own server
/// `tests` in real folders under `home`, and `open`'s user-facing server `kept` in a real folder too. Gives the
/// database, `done`'s id, and the three folders.
fn db_with_an_items_servers(home: &Path) -> (Db, i64, [PathBuf; 3]) {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let item = |text| db::add_queue_item(&conn, &p.id, text, &[], "", false).unwrap();
    let (done, open) = (item("done"), item("open"));
    let folders = ["preview", "tests", "kept"].map(|name| servers_root(home).join("p").join(name));
    for f in &folders {
        std::fs::create_dir_all(f.join("tree")).unwrap();
    }
    add(&conn, &p.id, "preview", done.id, true, &folders[0]);
    add(&conn, &p.id, "tests", done.id, false, &folders[1]);
    add(&conn, &p.id, "kept", open.id, true, &folders[2]);
    (Mutex::new(conn), done.id, folders)
}

fn server_names(db: &Db) -> Vec<String> {
    db::all_servers(&db.lock().unwrap()).unwrap().into_iter().map(|s| s.name).collect()
}

#[test]
fn a_user_facing_server_outlives_its_agent_and_stops_once_its_item_is_archived() {
    let home = scratch("archived-stop");
    let (db, done, [preview, tests, kept]) = db_with_an_items_servers(&home);

    // The agent finished by itself: only its own server stops.
    stop_ended_servers(&db, || Ok(home.clone()), |_| false).unwrap();
    assert!(preview.exists() && kept.exists());
    assert!(!tests.exists());
    assert_eq!(server_names(&db), ["preview", "kept"]);

    with_db(&db, |c| db::archive_queue_item(c, done, false)).unwrap();
    stop_ended_servers(&db, || Ok(home.clone()), |_| false).unwrap();
    assert!(!preview.exists());
    assert!(kept.exists());
    assert_eq!(server_names(&db), ["kept"]);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn every_server_of_an_agent_the_user_ended_stops_and_loses_its_folder() {
    let home = scratch("user-ended-stop");
    let (db, done, [preview, tests, kept]) = db_with_an_items_servers(&home);
    with_db(&db, |c| db::make_servers_agents_own(c, done)).unwrap();

    // While the agent is still closing, nothing of it stops.
    stop_ended_servers(&db, || panic!("home asked for"), |item| item == done).unwrap();
    assert_eq!(server_names(&db), ["preview", "tests", "kept"]);

    stop_ended_servers(&db, || Ok(home.clone()), |_| false).unwrap();
    assert!(!preview.exists() && !tests.exists());
    assert!(kept.exists());
    assert_eq!(server_names(&db), ["kept"]);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn ending_a_server_whose_shell_has_exited_still_ends_what_it_left_running() {
    let home = scratch("daemon-stop");
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let server = start(&conn, &home, &p.id, 1, &launch("daemon", "http://localhost:3", "sleep 30 > /dev/null 2>&1 & echo $! > ../child"), &plain).unwrap().server;
    let child_file = servers_root(&home).join(&p.id).join("daemon/child");
    let until = Instant::now() + Duration::from_secs(5);
    while (is_running(server.pid) || !std::fs::read_to_string(&child_file).is_ok_and(|s| s.ends_with('\n'))) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!is_running(server.pid), "the shell should have exited");
    let child: libc::pid_t = std::fs::read_to_string(&child_file).unwrap().trim().parse().unwrap();
    let group = server.pid as libc::pid_t;
    assert_eq!(unsafe { libc::getpgid(child) }, group);

    stop(&conn, &home, &server).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while unsafe { libc::getpgid(child) } == group && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_ne!(unsafe { libc::getpgid(child) }, group);
    assert!(db::all_servers(&conn).unwrap().is_empty());
    std::fs::remove_dir_all(&home).unwrap();
}
