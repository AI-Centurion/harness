//! Deleting the server folders no server owns.

use super::*;

#[test]
fn folders_without_a_row_go_and_so_do_project_folders_left_empty() {
    let home = scratch("sweep");
    let conn = db::open(":memory:").unwrap();
    let root = servers_root(&home);
    let (kept, orphan, lone) = (
        root.join("p/kept"),
        root.join("p/orphan"),
        root.join("q/lone"),
    );
    for f in [&kept, &orphan, &lone] {
        std::fs::create_dir_all(f.join("tree")).unwrap();
    }
    std::fs::create_dir_all(root.join("files")).unwrap();
    std::fs::write(root.join("files/secret"), "s").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let new = db::NewServer {
        project: &p.id,
        item: 1,
        name: "kept",
        url: "http://localhost",
        user_facing: true,
        pid: 0,
        folder: kept.to_str().unwrap(),
        branch: None,
    };
    db::add_server(&conn, &new).unwrap();
    let servers = db::all_servers(&conn).unwrap();

    sweep_folders(&home, &servers).unwrap();
    assert!(
        orphan.exists() && lone.exists(),
        "a folder changed in the last half hour may be a server starting"
    );

    crate::servers::sweep::sweep(&home, &servers, Duration::ZERO).unwrap();
    assert!(kept.join("tree").exists());
    assert!(!orphan.exists() && !root.join("q").exists());
    assert!(root.join("files/secret").exists());
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn without_a_servers_folder_there_is_nothing_to_sweep() {
    let home = scratch("sweep-none");
    crate::servers::sweep::sweep(&home, &[], Duration::ZERO).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}
