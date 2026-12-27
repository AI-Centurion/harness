//! Starting, listing and stopping servers, on temporary folders and an in-memory database.

use super::cli::{caller, parse, started_reply, MAX_NAME_CHARS};
use super::*;
use std::os::unix::fs::symlink;

mod ending;
#[cfg(target_os = "macos")]
mod leftover_processes;
mod listed_processes;
mod start_for_caller;
mod sweep;
mod waiting;

/// A fresh folder for test `name`, standing in for the home folder.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-servers-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

const NO_ROOTS: Roots = Roots { owned: &[], dropped: &[] };

fn launch<'a>(name: &'a str, url: &'a str, command: &'a str) -> Launch<'a> {
    Launch { name, url, command, user_facing: true, wait: false, database: None }
}

/// Waits up to 5 s for process `pid` to end.
fn wait_to_end(pid: u32) {
    let until = Instant::now() + Duration::from_secs(5);
    while is_running(pid) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// A git repository at `dir` with a committed `web/index.html`.
fn repo(dir: &Path) {
    std::fs::create_dir_all(dir.join("web")).unwrap();
    std::fs::write(dir.join("web/index.html"), "hello").unwrap();
    for args in [&["init", "-q"][..], &["add", "."], &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]] {
        crate::git::run("git", dir, args).unwrap();
    }
}

#[test]
fn a_launch_needs_a_plain_name_a_web_address_and_a_command() {
    assert!(check_launch(&launch("site_1.dev-x", "http://localhost:4321/a?b#c", "npm run dev")).is_ok());
    assert!(check_launch(&launch("s", "https://example.com", "x")).is_ok());
    let long = "a".repeat(MAX_NAME_CHARS + 1);
    for name in ["", ".hidden", "a/b", "a b", "..", long.as_str()] {
        let e = check_launch(&launch(name, "http://localhost", "x")).unwrap_err();
        assert!(e.contains("is no server name"), "{name}: {e}");
    }
    assert!(check_launch(&launch(&"a".repeat(MAX_NAME_CHARS), "http://localhost", "x")).is_ok());
    for url in ["localhost:3000", "ftp://x", "http://", "https:///path", "http://a b"] {
        assert_eq!(check_launch(&launch("s", url, "x")).unwrap_err(), format!("{url} is not an http or https address."));
    }
    assert_eq!(check_launch(&launch("s", "http://localhost", "  ")).unwrap_err(), "The command is empty.");
}

#[test]
fn the_command_needs_three_arguments() {
    assert_eq!(server_cli(&strings(&["a", "http://localhost"])).unwrap_err(), crate::usage("server"));
    assert_eq!(server_cli(&strings(&["--user-facing", "a", "http://localhost"])).unwrap_err(), crate::usage("server"));
    assert!(server_cli(&strings(&["a/b", "http://localhost", "x"])).unwrap_err().contains("is no server name"));
}

#[test]
fn the_user_facing_flag_may_come_anywhere() {
    let fields = |a: &[&str]| parse(&strings(a)).map(|l| (l.name.to_string(), l.url.to_string(), l.command.to_string(), l.user_facing)).unwrap();
    let expect = |user_facing| ("s".to_string(), "http://localhost".to_string(), "npm run dev".to_string(), user_facing);
    assert_eq!(fields(&["s", "http://localhost", "npm run dev"]), expect(false));
    for at in 0..=3 {
        let mut args = vec!["s", "http://localhost", "npm run dev"];
        args.insert(at, "--user-facing");
        assert_eq!(fields(&args), expect(true), "{at}");
    }
}

#[test]
fn the_wait_flag_may_come_anywhere_and_goes_with_user_facing() {
    let flags = |a: &[&str]| parse(&strings(a)).map(|l| (l.user_facing, l.wait)).unwrap();
    assert_eq!(flags(&["s", "http://localhost", "npm run dev"]), (false, false));
    assert_eq!(flags(&["--wait", "s", "http://localhost", "npm run dev"]), (false, true));
    assert_eq!(flags(&["--user-facing", "s", "http://localhost", "npm run dev", "--wait"]), (true, true));
}

#[test]
fn the_database_flag_takes_the_name_after_it() {
    let args = strings(&["--wait", "--database", "preview_a", "s", "http://localhost:1", "x"]);
    let launch = parse(&args).unwrap();
    assert_eq!((launch.database, launch.wait, launch.name), (Some("preview_a"), true, "s"));
    assert!(check_launch(&launch).is_ok());
    assert!(check_launch(&Launch { database: Some("crm"), ..launch }).is_err());
    assert!(parse(&strings(&["s", "http://localhost:1", "x", "--database"])).is_err());
}

#[test]
fn the_reply_names_the_process_and_says_how_long_the_server_lasts() {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let mut new = db::NewServer { project: &p.id, item: 1, name: "s", url: "http://localhost:1", user_facing: true, pid: 42, folder: "/f/s", branch: None, database: None };
    let shown = started_reply(&Started { server: db::add_server(&conn, &new).unwrap(), opens_browser: true });
    assert!(shown.contains("as process 42") && shown.contains("until the user deletes it") && shown.ends_with("/f/s/server.log."), "{shown}");
    assert!(shown.contains("Harness opens it in the user's browser"), "{shown}");
    (new.name, new.user_facing) = ("t", false);
    let own = started_reply(&Started { server: db::add_server(&conn, &new).unwrap(), opens_browser: false });
    assert!(own.contains("as process 42") && own.contains("it stops when you end") && own.contains("`harness-command server stop t`"), "{own}");
    assert!(!own.contains("browser"), "{own}");
}

#[test]
fn only_a_user_facing_server_with_none_running_under_its_name_opens() {
    assert!(browser::should_open(true, false));
    assert!(!browser::should_open(true, true));
    assert!(!browser::should_open(false, false));
    assert!(!browser::should_open(false, true));
}

#[test]
fn the_caller_is_found_by_its_pane() {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let item = db::add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap();
    conn.execute("UPDATE queue_items SET worker_pane = '%7' WHERE id = ?1", [item.id]).unwrap();
    assert_eq!(caller(&conn, Some("%7".into())).unwrap(), (p.id, item.id));
    assert!(caller(&conn, Some("%8".into())).unwrap_err().starts_with("This pane is not a Harness worker"));
    assert!(caller(&conn, None).unwrap_err().starts_with("Not run by Harness"));
}

#[test]
fn the_tree_is_the_git_working_tree_with_the_folder_inside_it() {
    let home = scratch("tree-of");
    let top = home.join("repo");
    repo(&top);
    assert_eq!(tree_of(&top.join("web")), (top.clone(), PathBuf::from("web")));
    assert_eq!(tree_of(&top), (top.clone(), PathBuf::new()));
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    assert_eq!(tree_of(&plain), (plain.clone(), PathBuf::new()));
    let gone = home.join("gone");
    assert_eq!(tree_of(&gone), (gone, PathBuf::new()));
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_copy_drops_git_owns_what_its_links_into_the_tree_lead_to_and_drops_its_links_into_the_caches() {
    let home = scratch("copy");
    let (source, cache, elsewhere) = (home.join("src"), home.join("caches/wt-1/target"), home.join("elsewhere"));
    for d in [&source.join("deep"), &cache.join("debug"), &elsewhere] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(source.join(".git"), "gitdir: /nowhere").unwrap();
    std::fs::write(source.join("deep/a.txt"), "a").unwrap();
    std::fs::write(cache.join("debug/app"), "binary").unwrap();
    std::fs::write(elsewhere.join("e.txt"), "e").unwrap();
    // A link in the cache back into the cache, found once the cache is copied.
    symlink(cache.join("debug"), cache.join("latest")).unwrap();
    symlink(&cache, source.join("target")).unwrap();
    symlink(source.join("deep/a.txt"), source.join("deep/abs.txt")).unwrap();
    symlink("a.txt", source.join("deep/rel.txt")).unwrap();
    symlink(&elsewhere, source.join("outside")).unwrap();
    symlink(home.join("missing"), source.join("broken")).unwrap();
    let dest = home.join("server/tree");
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();

    copy_tree(&source, &dest, &Roots { owned: std::slice::from_ref(&source), dropped: &[home.join("caches")] }).unwrap();

    assert!(!dest.join(".git").exists());
    let is_link = |p: &str| std::fs::symlink_metadata(dest.join(p)).unwrap().is_symlink();
    assert!(std::fs::symlink_metadata(dest.join("target")).is_err());
    assert!(!is_link("deep/abs.txt"));
    assert_eq!(std::fs::read_to_string(dest.join("deep/abs.txt")).unwrap(), "a");
    assert!(is_link("deep/rel.txt") && is_link("outside") && is_link("broken"));
    std::fs::remove_dir_all(&source).unwrap();
    assert_eq!(std::fs::read_to_string(dest.join("deep/abs.txt")).unwrap(), "a");
    assert_eq!(std::fs::read_to_string(cache.join("debug/app")).unwrap(), "binary");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_copy_of_a_main_checkout_drops_its_git_folder() {
    let home = scratch("copy-main");
    repo(&home.join("repo"));
    copy_tree(&home.join("repo"), &home.join("copy"), &NO_ROOTS).unwrap();
    assert!(!home.join("copy/.git").exists());
    assert_eq!(std::fs::read_to_string(home.join("copy/web/index.html")).unwrap(), "hello");
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_copy_of_a_folder_that_is_not_there_fails() {
    let home = scratch("copy-missing");
    assert!(copy_tree(&home.join("nothing"), &home.join("copy"), &NO_ROOTS).unwrap_err().starts_with("Could not copy"));
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_is_titled_by_its_trees_branch_or_its_commit_when_detached() {
    let home = scratch("branch");
    let top = home.join("repo");
    repo(&top);
    crate::git::run("git", &top, &["checkout", "-qb", "feature"]).unwrap();
    assert_eq!(branch_of(&top.join("web")).as_deref(), Some("feature"));
    crate::git::run("git", &top, &["checkout", "-q", "--detach"]).unwrap();
    let short = crate::git::run("git", &top, &["rev-parse", "--short", "HEAD"]).unwrap();
    assert_eq!(branch_of(&top), Some(short.trim().to_string()));
    assert_eq!(branch_of(&home), None);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_runs_from_its_copy_until_stopped_and_a_second_under_its_name_replaces_it() {
    let home = scratch("start");
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let top = home.join("repo");
    repo(&top);

    let first = start(&conn, &home, &p.id, 1, &launch("site", "http://localhost:1", "pwd; cat index.html; exec sleep 30"), &top.join("web")).unwrap().server;
    let folder = servers_root(&home).join(&p.id).join("site");
    assert_eq!((first.name.as_str(), first.url.as_str(), first.folder.as_str()), ("site", "http://localhost:1", folder.to_str().unwrap()));
    assert!(is_running(first.pid));
    assert!(first.branch.is_some());
    assert!(!folder.join("tree/.git").exists());
    // The working tree can go; the server's copy stays.
    std::fs::remove_dir_all(&top).unwrap();
    let log = folder.join("server.log");
    let until = Instant::now() + Duration::from_secs(5);
    while !std::fs::read_to_string(&log).unwrap().contains("hello") && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(std::fs::read_to_string(&log).unwrap(), format!("{}\nhello", folder.join("tree/web").display()));
    assert_eq!(listed(&conn).unwrap().iter().map(|s| (s.id, s.running)).collect::<Vec<_>>(), [(first.id, true)]);

    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let second = start(&conn, &home, &p.id, 1, &launch("site", "http://localhost:2", "exec sleep 30"), &plain).unwrap().server;
    assert!(!is_running(first.pid));
    assert!(is_running(second.pid));
    assert_eq!(second.branch, None);
    assert_eq!(db::all_servers(&conn).unwrap().iter().map(|s| s.id).collect::<Vec<_>>(), [second.id]);

    stop(&conn, &home, &second).unwrap();
    assert!(!is_running(second.pid));
    assert!(!folder.exists());
    assert!(db::all_servers(&conn).unwrap().is_empty());
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_restarted_server_keeps_the_database_it_was_started_with() {
    let home = scratch("database");
    let conn = db::open(Path::new(":memory:")).unwrap();
    let project = db::create_project(&conn, "p").unwrap().id;
    let first = Launch { database: Some("preview_restart_test"), ..launch("site", "http://localhost:1", "exec sleep 30") };
    repo(&home.join("tree"));
    start(&conn, &home, &project, 1, &first, &home.join("tree")).unwrap();
    let again = start(&conn, &home, &project, 1, &launch("site", "http://localhost:1", "exec sleep 30"), &home.join("tree")).unwrap().server;
    assert_eq!(again.database.as_deref(), Some("preview_restart_test"));
    assert!(started_reply(&Started { server: again.clone(), opens_browser: false }).contains("The database preview_restart_test is dropped with it."));
    end(&home, &db::Server { database: None, ..again }).unwrap();
}

#[test]
fn a_server_that_ended_is_listed_as_stopped_and_deleting_it_removes_its_folder() {
    let home = scratch("ended");
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let tree = home.join("tree");
    std::fs::create_dir_all(&tree).unwrap();
    let server = start(&conn, &home, &p.id, 1, &launch("quick", "http://localhost:3", "true"), &tree).unwrap().server;
    wait_to_end(server.pid);
    assert!(!listed(&conn).unwrap()[0].running);
    stop(&conn, &home, &server).unwrap();
    assert!(!Path::new(&server.folder).exists());
    assert!(db::all_servers(&conn).unwrap().is_empty());
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_that_cannot_start_leaves_no_folder_and_no_row() {
    let home = scratch("no-start");
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let e = start(&conn, &home, &p.id, 1, &launch("s", "http://localhost", "true"), &home.join("missing")).unwrap_err();
    assert!(e.starts_with("Could not copy"), "{e}");
    assert!(!servers_root(&home).join(&p.id).join("s").exists());
    assert!(db::all_servers(&conn).unwrap().is_empty());
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_folder_left_without_a_row_is_replaced() {
    let home = scratch("leftover");
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let folder = servers_root(&home).join(&p.id).join("s");
    std::fs::create_dir_all(folder.join("tree/old")).unwrap();
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let server = start(&conn, &home, &p.id, 1, &launch("s", "http://localhost", "true"), &plain).unwrap().server;
    assert!(!folder.join("tree/old").exists());
    stop(&conn, &home, &server).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn only_a_folder_under_the_servers_root_is_deleted() {
    let home = scratch("remove");
    let outside = home.join("keep");
    std::fs::create_dir_all(&outside).unwrap();
    for folder in [outside.clone(), servers_root(&home)] {
        assert!(remove_folder(&home, &folder).unwrap_err().contains("is not a server's folder"));
    }
    assert!(outside.exists());
    assert!(remove_folder(&home, &servers_root(&home).join("p/none")).is_ok());
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_process_that_is_no_group_leader_or_no_process_is_not_running() {
    let mut child = Command::new("sleep").arg("30").spawn().unwrap();
    assert!(!is_running(child.id()));
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(!is_running(u32::MAX));
    assert!(!is_running(0));
}

#[test]
fn checking_a_process_that_is_no_server_leaves_it_for_its_own_wait() {
    let mut child = Command::new("true").spawn().unwrap();
    let pid = libc::pid_t::try_from(child.id()).unwrap();
    // SAFETY: WNOWAIT leaves the ended child to be reaped by `child.wait`.
    unsafe {
        let mut info: libc::siginfo_t = std::mem::zeroed();
        libc::waitid(libc::P_PID, pid as libc::id_t, &mut info, libc::WEXITED | libc::WNOWAIT);
    }
    assert!(!is_running(child.id()));
    assert!(child.wait().unwrap().success());
}

#[test]
fn only_user_facing_servers_are_listed_and_an_agents_own_stop_once_it_has_none() {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let add = |name, item, user_facing| {
        let new = db::NewServer { project: &p.id, item, name, url: "http://localhost", user_facing, pid: 0, folder: "/f", branch: None, database: None };
        db::add_server(&conn, &new).unwrap().id
    };
    let shown = add("shown", 1, true);
    let (live, ended) = (add("live", 1, false), add("ended", 2, false));
    conn.execute("INSERT INTO servers (project_id, name, url, pid, folder, started_at, user_facing) VALUES (?1, 'old', 'http://x', 0, '/f', '', 0)", [&p.id]).unwrap();
    let unowned = conn.last_insert_rowid();
    assert_eq!(listed(&conn).unwrap().iter().map(|s| s.id).collect::<Vec<_>>(), [shown]);
    let to_stop = servers_to_stop(&conn, |item| item == 1).unwrap();
    assert_eq!(to_stop.iter().map(|s| s.id).collect::<Vec<_>>(), [ended, unowned]);
    assert!(!to_stop.iter().any(|s| s.id == live));
}

#[test]
fn a_runner_server_has_nothing_to_end_here_and_runs_only_while_its_run_does() {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let run = db::ListingRun { project: &p.id, item: 1, branch: None, run_id: "a run no agent is on", proxy_port: 4000 };
    let server = db::RunnerServer { name: "web".into(), address: "http://localhost:3000".into(), path: "/".into(), running: true };
    db::save_runner_servers(&conn, &run, &[server]).unwrap();
    let [listed] = &super::listed(&conn).unwrap()[..] else { panic!("one server") };
    assert!(!listed.running);
    stop(&conn, Path::new("/nowhere"), listed).unwrap();
    assert!(db::all_servers(&conn).unwrap().is_empty());
}
