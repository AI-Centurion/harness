//! Ending the processes and deleting the server folders no server owns.

use super::*;
use crate::command_runs::{Processes, SystemProcesses};

#[test]
fn folders_without_a_row_go_and_so_do_project_folders_left_empty() {
    let home = scratch("sweep");
    let conn = db::open(":memory:").unwrap();
    let root = servers_root(&home);
    let (kept, orphan, lone) = (root.join("p/kept"), root.join("p/orphan"), root.join("q/lone"));
    for f in [&kept, &orphan, &lone] {
        std::fs::create_dir_all(f.join("tree")).unwrap();
    }
    std::fs::create_dir_all(root.join("files")).unwrap();
    std::fs::write(root.join("files/secret"), "s").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let new = db::NewServer { project: &p.id, item: 1, name: "kept", url: "http://localhost", user_facing: true, pid: 0, folder: kept.to_str().unwrap(), branch: None };
    db::add_server(&conn, &new).unwrap();
    let servers = db::all_servers(&conn).unwrap();

    sweep_folders(&home, &servers).unwrap();
    assert!(orphan.exists() && lone.exists(), "a folder changed in the last half hour may be a server starting");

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

/// Starts a server called `name` whose shell exits at once, leaving `sleep` running as a child of launchd, as a server
/// is once the command that started it ends; gives its row.
fn start_left_running(conn: &Connection, home: &Path, name: &str) -> db::Server {
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let project = db::list_projects(conn, true).unwrap().first().map(|p| p.id.clone());
    let project = project.unwrap_or_else(|| db::create_project(conn, "p").unwrap().id);
    let server = start(conn, home, &project, 1, &launch(name, "http://localhost:3", "sleep 30 &"), &plain).unwrap().server;
    wait_to_end(server.pid);
    assert!(group_alive(server.pid as libc::pid_t), "sleep should still run");
    server
}

#[test]
fn processes_without_a_row_end_even_when_their_folder_is_gone_and_a_servers_own_keep_running() {
    let home = scratch("sweep-processes");
    let conn = db::open(":memory:").unwrap();
    let [kept, no_row, no_folder] = ["kept", "no-row", "no-folder"].map(|name| start_left_running(&conn, &home, name));
    let alive = |s: &db::Server| group_alive(s.pid as libc::pid_t);
    for s in [&no_row, &no_folder] {
        db::delete_server(&conn, s.id).unwrap();
    }
    std::fs::remove_dir_all(&no_folder.folder).unwrap();
    let servers = db::all_servers(&conn).unwrap();

    sweep_folders(&home, &servers).unwrap();
    assert!(!alive(&no_folder));
    assert!(alive(&no_row), "a folder changed in the last half hour may be a server starting");

    crate::servers::sweep::sweep(&home, &servers, Duration::ZERO).unwrap();
    assert!(!alive(&no_row) && !Path::new(&no_row.folder).exists());
    assert!(alive(&kept));

    stop(&conn, &home, &kept).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_process_in_a_group_another_process_leads_keeps_running() {
    let home = scratch("sweep-others");
    let folder = servers_root(&home).join("p/gone");
    std::fs::create_dir_all(&folder).unwrap();
    // The inner shell exits, so launchd is the parent of its `sleep`, which stays in the outer shell's group.
    let script = format!("(cd '{}' && sleep 30 &) ; sleep 30; true", folder.display());
    let pid = spawn(&script, &home, File::create(home.join("log")).unwrap()).unwrap();
    let orphan_runs = || SystemProcesses.list().iter().any(|p| p.parent == 1 && SystemProcesses.current_folder(p.id).as_deref() == Some(folder.as_path()));
    let until = Instant::now() + Duration::from_secs(5);
    while !orphan_runs() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(orphan_runs(), "the inner sleep should run as a child of launchd");

    crate::servers::sweep::sweep(&home, &[], Duration::ZERO).unwrap();
    assert!(is_running(pid));
    end_group(pid);
    std::fs::remove_dir_all(&home).unwrap();
}
