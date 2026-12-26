use super::*;

fn add_server(conn: &Connection, project: &str, name: &str, url: &str, pid: u32, folder: &str) -> Result<Server, String> {
    super::add_server(conn, &NewServer { project, item: 7, name, url, user_facing: true, pid, folder, branch: Some("feature"), database: None })
}

#[test]
fn a_server_is_added_found_by_id_and_name_listed_and_deleted() {
    let conn = open(":memory:").unwrap();
    let (p, q) = (create_project(&conn, "p").unwrap(), create_project(&conn, "q").unwrap());
    let a = add_server(&conn, &p.id, "site", "http://localhost:1", 11, "/f/a").unwrap();
    assert_eq!((a.project_id.as_str(), a.name.as_str(), a.url.as_str(), a.pid, a.folder.as_str(), a.running), (p.id.as_str(), "site", "http://localhost:1", 11, "/f/a", false));
    assert!(a.started_at.ends_with('Z'));
    assert_eq!((a.user_facing, a.item_id, a.branch.as_deref()), (true, Some(7), Some("feature")));
    let b = add_server(&conn, &q.id, "site", "http://localhost:2", 12, "/f/b").unwrap();
    assert!(add_server(&conn, &p.id, "site", "http://localhost:3", 13, "/f/c").is_err());
    assert_eq!(server(&conn, a.id).unwrap(), Some(a.clone()));
    assert_eq!(server_named(&conn, &q.id, "site").unwrap(), Some(b.clone()));
    assert_eq!(server_named(&conn, &q.id, "other").unwrap(), None);
    let mut all = vec![a.clone(), b.clone()];
    all.sort_by(|x, y| x.project_id.cmp(&y.project_id));
    assert_eq!(all_servers(&conn).unwrap(), all);
    delete_server(&conn, a.id).unwrap();
    assert_eq!(server(&conn, a.id).unwrap(), None);
    assert_eq!(all_servers(&conn).unwrap(), [b]);
}

#[test]
fn servers_are_split_into_the_users_and_the_agents_own() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let mut new = NewServer { project: &p.id, item: 3, name: "shown", url: "http://localhost", user_facing: true, pid: 1, folder: "/f", branch: None, database: None };
    let shown = super::add_server(&conn, &new).unwrap();
    (new.name, new.user_facing) = ("own", false);
    let own = super::add_server(&conn, &new).unwrap();
    assert_eq!((own.user_facing, own.item_id), (false, Some(3)));
    assert_eq!(user_facing_servers(&conn).unwrap(), std::slice::from_ref(&shown));
    assert_eq!(agent_servers(&conn).unwrap(), std::slice::from_ref(&own));
    assert_eq!(all_servers(&conn).unwrap(), [shown, own]);
}

#[test]
fn making_an_items_servers_the_agents_own_leaves_other_items_servers() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let mut new = NewServer { project: &p.id, item: 3, name: "preview", url: "http://localhost", user_facing: true, pid: 1, folder: "/f", branch: None, database: None };
    let preview = super::add_server(&conn, &new).unwrap();
    (new.name, new.user_facing) = ("tests", false);
    let tests = super::add_server(&conn, &new).unwrap();
    (new.name, new.item, new.user_facing) = ("other", 4, true);
    let other = super::add_server(&conn, &new).unwrap();
    make_servers_agents_own(&conn, 3).unwrap();
    assert_eq!(user_facing_servers(&conn).unwrap(), [other]);
    assert_eq!(agent_servers(&conn).unwrap(), [Server { user_facing: false, ..preview }, tests]);
}

#[test]
fn ending_a_worker_in_working_or_checks_closes_it_and_makes_its_servers_the_agents_own() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    for (state, left_in) in [("working", "stopped"), ("checks", "checks")] {
        let id = add_untriaged_item(&conn, &p.id, state).unwrap();
        conn.execute("UPDATE queue_items SET state = ?2, worker_pane = '%9' WHERE id = ?1", params![id, state]).unwrap();
        let new = NewServer { project: &p.id, item: id, name: state, url: "http://localhost", user_facing: true, pid: 1, folder: "/f", branch: None, database: None };
        super::add_server(&conn, &new).unwrap();
        end_worker(&conn, id).unwrap();
        let item = queue_item(&conn, id).unwrap();
        assert_eq!((item.state.as_str(), item.worker_pane), (left_in, None), "{state}");
        assert!(server_named(&conn, &p.id, state).unwrap().is_some_and(|s| !s.user_facing), "{state}");
    }
}
