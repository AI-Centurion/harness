//! Stopping the servers agents started for themselves once their agent ends.

use super::*;
use crate::Db;

/// A database holding project `p`'s agent servers `live` (item 1) and `ended` (item 2), both with process id 0, which
/// never runs, and `ended`'s folder at `folder`.
fn db_with_agent_servers(folder: &Path) -> (Db, i64, i64) {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let add = |name, item, folder: &Path| {
        let new = db::NewServer { project: &p.id, item, name, url: "http://localhost", user_facing: false, pid: 0, folder: folder.to_str().unwrap(), branch: None };
        db::add_server(&conn, &new).unwrap().id
    };
    let live = add("live", 1, Path::new("/f"));
    let ended = add("ended", 2, folder);
    (Mutex::new(conn), live, ended)
}

fn server_ids(db: &Db) -> Vec<i64> {
    db::all_servers(&db.lock().unwrap()).unwrap().iter().map(|s| s.id).collect()
}

#[test]
fn with_every_agent_live_nothing_stops_and_home_is_not_asked() {
    let (db, live, ended) = db_with_agent_servers(Path::new("/f"));
    stop_agent_servers(&db, || panic!("home asked for"), |_| true).unwrap();
    assert_eq!(server_ids(&db), [live, ended]);
}

#[test]
fn a_server_whose_agent_ended_loses_its_folder_and_row() {
    let home = scratch("agent-stop");
    let folder = servers_root(&home).join("p/ended");
    std::fs::create_dir_all(folder.join("tree")).unwrap();
    let (db, live, _) = db_with_agent_servers(&folder);
    stop_agent_servers(&db, || Ok(home.clone()), |item| item == 1).unwrap();
    assert!(!folder.exists());
    assert_eq!(server_ids(&db), [live]);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn without_a_home_folder_nothing_stops() {
    let (db, live, ended) = db_with_agent_servers(Path::new("/f"));
    assert_eq!(stop_agent_servers(&db, || Err("no home".into()), |item| item == 1).unwrap_err(), "no home");
    assert_eq!(server_ids(&db), [live, ended]);
}

#[test]
fn a_folder_outside_the_servers_root_keeps_its_row() {
    let home = scratch("agent-outside");
    let (db, live, ended) = db_with_agent_servers(&home);
    let e = stop_agent_servers(&db, || Ok(home.clone()), |item| item == 1).unwrap_err();
    assert!(e.contains("is not a server's folder"), "{e}");
    assert!(home.exists());
    assert_eq!(server_ids(&db), [live, ended]);
    std::fs::remove_dir_all(&home).unwrap();
}
