//! Stopping servers whose agent ended or whose item was archived.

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

/// Records server `name` of item `item` with process id 0, which never runs; gives its id.
fn add(
    conn: &Connection,
    project: &str,
    name: &str,
    item: i64,
    user_facing: bool,
    folder: &Path,
) -> i64 {
    let new = db::NewServer {
        project,
        item,
        name,
        url: "http://localhost",
        user_facing,
        pid: 0,
        folder: folder.to_str().unwrap(),
        branch: None,
    };
    db::add_server(conn, &new).unwrap().id
}

fn server_ids(db: &Db) -> Vec<i64> {
    db::all_servers(&db.lock().unwrap())
        .unwrap()
        .iter()
        .map(|s| s.id)
        .collect()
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
    assert_eq!(
        stop_ended_servers(&db, || Err("no home".into()), |item| item == 1).unwrap_err(),
        "no home"
    );
    assert_eq!(server_ids(&db), [live, ended]);
}

#[test]
fn a_folder_outside_the_servers_root_keeps_its_row_and_the_other_servers_still_stop() {
    let home = scratch("agent-outside");
    let (db, live, ended) = db_with_agent_servers(&home);
    let other = servers_root(&home).join("p/other");
    std::fs::create_dir_all(&other).unwrap();
    let project = db::list_projects(&db.lock().unwrap(), true).unwrap()[0]
        .id
        .clone();
    add(&db.lock().unwrap(), &project, "other", 3, false, &other);
    let e = stop_ended_servers(&db, || Ok(home.clone()), |item| item == 1).unwrap_err();
    assert!(e.contains("is not a server's folder"), "{e}");
    assert!(home.exists() && !other.exists());
    assert_eq!(server_ids(&db), [live, ended]);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_user_facing_server_outlives_its_agent_and_stops_once_its_item_is_archived() {
    let home = scratch("archived");
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let item = |text| db::add_queue_item(&conn, &p.id, text, &[], "", false).unwrap();
    let (open, done) = (item("open"), item("done"));
    let folder = servers_root(&home).join(&p.id).join("done");
    std::fs::create_dir_all(folder.join("tree")).unwrap();
    let kept = add(&conn, &p.id, "open", open.id, true, Path::new("/f"));
    add(&conn, &p.id, "done", done.id, true, &folder);
    let db = Mutex::new(conn);
    stop_ended_servers(&db, || panic!("home asked for"), |_| false).unwrap();
    with_db(&db, |c| db::archive_queue_item(c, done.id, false)).unwrap();
    stop_ended_servers(&db, || Ok(home.clone()), |_| false).unwrap();
    assert!(!folder.exists());
    assert_eq!(server_ids(&db), [kept]);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn ending_a_server_whose_shell_has_exited_still_ends_what_it_left_running() {
    let home = scratch("daemon");
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let tree = home.join("tree");
    std::fs::create_dir_all(&tree).unwrap();
    let launch = launch(
        "bg",
        "http://localhost",
        "sleep 30 > /dev/null 2>&1 & echo $! > ../child",
    );
    let server = start(&conn, &home, &p.id, 1, &launch, &tree).unwrap();
    let child_file = Path::new(&server.folder).join("child");
    let until = Instant::now() + Duration::from_secs(5);
    while (is_running(server.pid) || !child_file.exists()) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    let child: libc::pid_t = std::fs::read_to_string(&child_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(!is_running(server.pid));
    let group = libc::pid_t::try_from(server.pid).unwrap();
    // SAFETY: getpgid only reads process state.
    assert_eq!(unsafe { libc::getpgid(child) }, group);
    stop(&conn, &home, &server).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    // SAFETY: as above.
    while unsafe { libc::getpgid(child) } == group && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    // SAFETY: as above.
    assert_ne!(unsafe { libc::getpgid(child) }, group);
    assert!(db::all_servers(&conn).unwrap().is_empty());
    std::fs::remove_dir_all(&home).unwrap();
}
