//! What a runner may and may not do with its servers' connections, and its two paths.

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::connections::{Connections, Leaving};
use super::servers::{port_of, read_list};
use super::two_paths::{Arriving, Unconfirmed};
use super::*;

const WINDOW: usize = 512 * 1024;

fn frame(number: u64) -> Vec<u8> {
    number.to_be_bytes().to_vec()
}

#[test]
fn frames_are_read_in_order_each_once_whichever_path_is_faster() {
    let mut arriving = Arriving::default();
    assert_eq!(arriving.take(frame(1)), Some(vec![]));
    assert_eq!(arriving.take(frame(1)), Some(vec![]));
    assert_eq!(arriving.take(frame(0)), Some(vec![frame(0), frame(1)]));
    assert_eq!(arriving.take(frame(0)), Some(vec![]));
    assert_eq!(arriving.take(frame(2)), Some(vec![frame(2)]));
    assert_eq!(arriving.take(vec![1]), None);
}

#[test]
fn a_frame_that_never_comes_closes_the_tunnel() {
    let mut arriving = Arriving::default();
    assert!((1..30_000).any(|n| arriving.take(frame(n)).is_none()));
}

#[test]
fn frames_the_runner_confirmed_are_not_sent_again() {
    let mut unconfirmed = Unconfirmed::default();
    (0..4).for_each(|n| unconfirmed.add(frame(n)));
    unconfirmed.confirmed(2);
    assert_eq!(unconfirmed.take_all(), [frame(2), frame(3)]);
    assert!(unconfirmed.take_all().is_empty());
}

#[test]
fn a_list_of_servers_names_only_addresses_on_the_runner() {
    let list = |address: &str, name: &str, path: &str| read_list(&json!({ "op": "servers", "servers": [{ "name": name, "address": address, "path": path, "running": true }] }));
    assert_eq!(list("http://localhost:5173", "web", "/a?b=1").unwrap()[0].name, "web");
    for address in ["http://192.168.1.1:80", "http://localhost", "http://localhost:0", "http://localhost:+80", "http://localhost:80/x", "http://localhost:80@evil.example", "ftp://localhost:21"] {
        assert!(list(address, "web", "/").is_err(), "{address}");
    }
    assert!(list("http://localhost:1", "../web", "/").is_err());
    assert!(list("http://localhost:1", "web", "//evil.example\n").is_err());
    assert!(list("http://localhost:1", "web", "@evil.example").is_err());
    assert_eq!(port_of("https://localhost:8443"), Some(8443));
}

fn data(bytes: usize) -> Option<Msg> {
    Some(Msg::new(json!({ "op": "data" }), vec![0; bytes]))
}

fn connections() -> (Connections, mpsc::Receiver<Leaving>) {
    let (leave, leaving) = mpsc::channel(64);
    (Connections::new(leave), leaving)
}

#[test]
fn a_runner_opens_no_connection_and_sends_no_more_than_it_may() {
    tauri::async_runtime::block_on(async {
        let (mut connections, _leaving) = connections();
        assert!(connections.arrived(2, data(1), false).is_err());
        let (stream, _page) = connections.open();
        assert_eq!(stream, 2);
        assert!(connections.arrived(3, data(1), false).is_err());
        assert!(connections.arrived(stream, data(WINDOW), false).is_ok());
        assert!(connections.arrived(stream, data(1), false).is_err());
        let taken = |bytes: u64| Some(Msg::new(json!({ "op": "taken", "bytes": bytes }), []));
        assert!(connections.arrived(stream, taken(1), false).is_err());
        assert!(connections.arrived(stream, taken(u64::MAX), false).is_err());
    });
}

#[test]
fn a_connection_carries_bytes_both_ways_and_ends_with_either_side() {
    tauri::async_runtime::block_on(async {
        let (mut connections, mut leaving) = connections();
        let (stream, mut page) = connections.open();
        page.write_all(b"GET /").await.unwrap();
        let (to, sent) = leaving.recv().await.unwrap();
        assert_eq!((to, sent.unwrap().body), (stream, b"GET /".to_vec()));
        connections.arrived(stream, Some(Msg::new(json!({ "op": "data" }), "hello")), true).unwrap();
        let mut answer = String::new();
        page.read_to_string(&mut answer).await.unwrap();
        assert_eq!(answer, "hello");
        // Late messages of a stream that ended are neither sent nor an error.
        assert!(!connections.sends(stream, false));
        assert!(connections.arrived(stream, data(1), false).is_ok());

        let (stream, page) = connections.open();
        drop(page);
        assert!(matches!(leaving.recv().await, Some((ended, None)) if ended == stream || ended == 2));
    });
}

#[test]
fn a_page_that_reads_slowly_makes_the_runner_wait_and_a_slow_server_the_page() {
    tauri::async_runtime::block_on(async {
        let (mut connections, mut leaving) = connections();
        let (stream, mut page) = connections.open();
        let writing = tokio::spawn(async move { page.write_all(&vec![1; 3 * WINDOW]).await.map(|_| page) });
        let mut sent = 0;
        while let Ok(Some((_, Some(msg)))) = tokio::time::timeout(Duration::from_millis(200), leaving.recv()).await {
            sent += msg.body.len();
        }
        assert_eq!(sent, WINDOW);
        connections.arrived(stream, Some(Msg::new(json!({ "op": "taken", "bytes": WINDOW }), [])), false).unwrap();
        assert!(tokio::time::timeout(Duration::from_secs(2), leaving.recv()).await.is_ok());
        writing.abort();
    });
}
