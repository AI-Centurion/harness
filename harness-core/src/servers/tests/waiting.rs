//! `harness server --wait`: a server that answers, one that ends first, and one that never answers.

use std::cell::Cell;
use std::net::TcpListener;

use super::super::waiting::{answers, wait_for};
use super::*;

const LONG: Duration = Duration::from_secs(20);

/// A server running `command`, started in a fresh home folder for test `name`.
fn started(name: &str, command: &str) -> (PathBuf, Connection, db::Server) {
    let home = scratch(name);
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let server = start(&conn, &home, &p.id, 1, &launch("site", "http://localhost:9", command), &plain).unwrap().server;
    (home, conn, server)
}

#[test]
fn it_returns_once_the_address_answers() {
    let (home, conn, server) = started("wait-answers", "exec sleep 30");
    let tries = Cell::new(0);
    let third = |url: &str| {
        assert_eq!(url, "http://localhost:9");
        tries.set(tries.get() + 1);
        tries.get() == 3
    };
    assert_eq!(wait_for(&server, LONG, third), Ok(()));
    stop(&conn, &home, &server).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_that_exits_fails_with_the_end_of_its_log_even_when_another_program_answers() {
    let (home, conn, server) = started("wait-exits", "echo the port is taken; exit 1");
    wait_to_end(server.pid);
    let error = wait_for(&server, LONG, |_| true).unwrap_err();
    assert!(error.starts_with("site exited before http://localhost:9 answered.") && error.ends_with("server.log ---\nthe port is taken"), "{error}");
    stop(&conn, &home, &server).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_server_that_does_not_answer_in_time_is_left_running() {
    let (home, conn, server) = started("wait-silent", "exec sleep 30");
    let error = wait_for(&server, Duration::ZERO, |_| false).unwrap_err();
    assert!(error.contains("did not answer at http://localhost:9 within 0 seconds. It is still running") && error.ends_with("server.log, is empty."), "{error}");
    assert!(is_running(server.pid));
    stop(&conn, &home, &server).unwrap();
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_wait_refuses_an_address_another_program_answers_at() {
    let home = scratch("wait-taken");
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            use std::io::{Read, Write};
            let _ = stream.read(&mut [0; 1024]);
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    let waiting = Launch { wait: true, ..launch("site", &url, "exec sleep 30") };
    let error = start(&conn, &home, &p.id, 1, &waiting, &home).unwrap_err();
    assert!(error.starts_with(&format!("Another program already answers at {url}")), "{error}");
    assert!(db::all_servers(&conn).unwrap().is_empty());
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn an_address_nothing_listens_at_does_not_answer() {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    assert!(!answers(&format!("http://127.0.0.1:{port}")));
}
