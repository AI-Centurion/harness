use super::*;

fn listing<'a>(project: &'a str, item: i64, run_id: &'a str) -> ListingRun<'a> {
    ListingRun { project, item, branch: Some("feature"), run_id, proxy_port: 4000 }
}

fn on_runner(name: &str, port: u16) -> RunnerServer {
    RunnerServer { name: name.into(), address: format!("http://localhost:{port}"), path: "/app?x=1".into(), running: true }
}

/// Each server's name, address on this Mac, run and whether it runs.
fn rows(conn: &Connection) -> Vec<(String, String, String, bool)> {
    all_servers(conn).unwrap().into_iter().map(|s| (s.name, s.url, s.run_id.unwrap_or_default(), s.running)).collect()
}

fn row(name: &str, url: &str, run: &str, running: bool) -> (String, String, String, bool) {
    (name.into(), url.into(), run.into(), running)
}

#[test]
fn a_runs_servers_are_the_ones_its_runner_lists() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap().id;
    let run = listing(&p, 7, "run-1");
    save_runner_servers(&conn, &run, &[on_runner("Web.app", 3000), on_runner("docs", 3001)]).unwrap();
    let web = server_with_host_name(&conn, "web-app").unwrap().unwrap();
    assert_eq!((web.runner_address.as_deref(), web.item_id, web.pid, web.branch.as_deref()), (Some("http://localhost:3000"), Some(7), 0, Some("feature")));
    save_runner_servers(&conn, &run, &[RunnerServer { running: false, ..on_runner("Web.app", 3000) }]).unwrap();
    assert_eq!(rows(&conn), [row("Web.app", "http://web-app.localhost:4000/app?x=1", "run-1", false)]);
}

#[test]
fn a_server_of_an_earlier_run_stays_until_it_is_started_again_under_its_name() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap().id;
    save_runner_servers(&conn, &listing(&p, 7, "run-1"), &[on_runner("web", 3000)]).unwrap();
    save_runner_servers(&conn, &listing(&p, 7, "run-2"), &[]).unwrap();
    assert_eq!(rows(&conn), [row("web", "http://web.localhost:4000/app?x=1", "run-1", true)]);
    save_runner_servers(&conn, &listing(&p, 7, "run-2"), &[on_runner("web", 3000)]).unwrap();
    assert_eq!(rows(&conn), [row("web", "http://web.localhost:4000/app?x=1", "run-2", true)]);
}

#[test]
fn a_runner_replaces_no_server_of_this_mac_or_another_item() {
    let conn = open(":memory:").unwrap();
    let (p, q) = (create_project(&conn, "p").unwrap().id, create_project(&conn, "q").unwrap().id);
    let mac = NewServer { project: &p, item: 7, name: "web", url: "http://localhost:3000", user_facing: true, pid: 11, folder: "/f", branch: None, database: None };
    let mac = add_server(&conn, &mac).unwrap();
    save_runner_servers(&conn, &listing(&p, 7, "run-1"), &[on_runner("web", 3000)]).unwrap();
    save_runner_servers(&conn, &listing(&q, 8, "run-2"), &[on_runner("web-7", 3000)]).unwrap();
    assert_eq!(server(&conn, mac.id).unwrap(), Some(mac));
    // Every server on a runner has a host name of its own, in any project.
    let mut hosts: Vec<_> = all_servers(&conn).unwrap().into_iter().filter_map(|s| s.host_name).collect();
    hosts.sort();
    assert_eq!(hosts, ["web-7", "web-7-8"]);
}
