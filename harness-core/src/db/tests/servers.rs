use super::*;

#[test]
fn a_server_is_added_found_by_id_and_name_listed_and_deleted() {
    let conn = open(":memory:").unwrap();
    let (p, q) = (create_project(&conn, "p").unwrap(), create_project(&conn, "q").unwrap());
    let a = add_server(&conn, &p.id, "site", "http://localhost:1", 11, "/f/a", Some("feature")).unwrap();
    assert_eq!((a.project_id.as_str(), a.name.as_str(), a.url.as_str(), a.pid, a.folder.as_str(), a.running), (p.id.as_str(), "site", "http://localhost:1", 11, "/f/a", false));
    assert!(a.started_at.ends_with('Z'));
    assert_eq!(a.branch.as_deref(), Some("feature"));
    let b = add_server(&conn, &q.id, "site", "http://localhost:2", 12, "/f/b", None).unwrap();
    assert!(add_server(&conn, &p.id, "site", "http://localhost:3", 13, "/f/c", None).is_err());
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
