use super::*;
use std::os::unix::fs::PermissionsExt;

fn launch(database: Option<&str>) -> Launch<'_> {
    Launch { name: "site", url: "http://localhost:1", command: "x", user_facing: true, wait: false, database }
}

/// A database with a project whose servers are `servers` (name, database); returns their rows too.
fn servers(servers: &[(&str, Option<&str>)]) -> (Connection, Vec<db::Server>) {
    let conn = db::open(Path::new(":memory:")).unwrap();
    let project = db::create_project(&conn, "p").unwrap().id;
    let add = |&(name, database): &(&str, Option<&str>)| {
        let new = db::NewServer { project: &project, item: 1, name, url: "http://localhost:1", user_facing: true, pid: 0, folder: "/f", branch: None, database };
        db::add_server(&conn, &new).unwrap()
    };
    let rows = servers.iter().map(add).collect();
    (conn, rows)
}

#[test]
fn only_a_plain_name_with_the_prefix_is_taken() {
    assert!(check_name("preview_crm_2").is_ok());
    let long = format!("{PREFIX}{}", "a".repeat(MAX_NAME_BYTES));
    for name in ["", "crm", "crm_preview", "preview_", "preview_A", "preview_a-b", "preview_a b", "--force", "preview_é", long.as_str()] {
        assert!(check_name(name).is_err(), "{name}");
    }
}

#[test]
fn a_restarted_server_keeps_its_database_unless_another_is_named() {
    let (conn, rows) = servers(&[("site", Some("preview_a"))]);
    let old = Some(&rows[0]);
    assert_eq!(database_of_new_server(&conn, &launch(None), old), Ok(Some("preview_a".into())));
    assert_eq!(database_of_new_server(&conn, &launch(Some("preview_a")), old), Ok(Some("preview_a".into())));
    assert_eq!(database_of_new_server(&conn, &launch(Some("preview_b")), old), Ok(Some("preview_b".into())));
    assert_eq!(database_of_new_server(&conn, &launch(None), None), Ok(None));
}

#[test]
fn a_database_of_another_server_is_refused() {
    let (conn, _) = servers(&[("worker", Some("preview_a"))]);
    let e = database_of_new_server(&conn, &launch(Some("preview_a")), None).unwrap_err();
    assert!(e.contains("belongs to the server worker"), "{e}");
}

#[test]
fn dropping_runs_dropdb_on_that_database_alone() {
    let dir = std::env::temp_dir().join(format!("harness-dropdb-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (program, log) = (dir.join("dropdb"), dir.join("log"));
    std::fs::write(&program, format!("#!/bin/sh\necho \"$*\" >> '{}'\n", log.display())).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let program = program.to_str().unwrap();
    drop_with(program, "preview_a").unwrap();
    assert!(drop_with(program, "crm").is_err());
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "--if-exists --force preview_a\n");
    assert!(drop_with("/nowhere/dropdb", "preview_a").unwrap_err().starts_with("Could not drop the database preview_a"));
}
