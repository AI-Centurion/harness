use axum::body::Body;
use serde_json::json;

use super::*;

fn opening(server: i64, phone: &str) -> OpenServer {
    OpenServer { server, phone: phone.into() }
}

#[test]
fn a_ticket_works_once_and_lets_its_browser_come_back() {
    let (grants, now) = (Grants::default(), Instant::now());
    grants.issue("t", opening(1, "phone"), now);
    assert_eq!(grants.take("other", "browser", now), None);
    assert_eq!(grants.take("t", "browser", now), Some(opening(1, "phone")));
    assert_eq!(grants.take("t", "thief", now), None);
    assert_eq!(grants.of("browser"), Some(opening(1, "phone")));
    assert_eq!(grants.of("thief"), None);
}

#[test]
fn a_ticket_stops_working_after_a_minute() {
    let (grants, now) = (Grants::default(), Instant::now());
    grants.issue("t", opening(1, "phone"), now);
    assert_eq!(grants.take("t", "browser", now + Duration::from_secs(60)), None);
}

#[test]
fn opening_another_server_closes_the_one_the_phone_had_open() {
    let (grants, now) = (Grants::default(), Instant::now());
    for (ticket, server, phone, browser) in [("a", 1, "phone", "b1"), ("b", 1, "tablet", "b2"), ("c", 2, "phone", "b3")] {
        grants.issue(ticket, opening(server, phone), now);
        grants.take(ticket, browser, now);
    }
    assert_eq!(grants.of("b1"), None);
    assert_eq!(grants.of("b2"), Some(opening(1, "tablet")));
    assert_eq!(grants.of("b3"), Some(opening(2, "phone")));
}

#[test]
fn a_server_starts_at_the_path_in_its_url() {
    assert_eq!(path("http://localhost:5173/mock.html?scenario=empty#top"), "/mock.html?scenario=empty#top");
    assert_eq!(path("http://localhost:3000"), "/");
}

#[test]
fn a_request_has_the_pages_origin_where_a_browser_sends_one() {
    let asked = |method: &str| json!({ "method": method, "path": "/a?b=1", "headers": [["accept", "x"], ["accept-encoding", "br"], ["bad name", "y"]] });
    let get = request::to_request(&asked("GET"), "https://pages.test", Body::empty()).unwrap();
    assert_eq!((get.uri().to_string().as_str(), get.headers()["accept"].to_str().unwrap()), ("/a?b=1", "x"));
    assert_eq!(get.headers()["accept-encoding"], "identity");
    assert!(get.headers().get("origin").is_none());
    let post = request::to_request(&asked("POST"), "https://pages.test", Body::empty()).unwrap();
    assert_eq!(post.headers()["origin"], "https://pages.test");
    assert!(request::to_request(&json!({ "method": "GET", "path": "http://elsewhere.test/" }), "", Body::empty()).is_err());
}

#[test]
fn a_websocket_is_opened_as_the_servers_own_page_would() {
    let address = Address { https: false, host: "localhost".into(), port: 5173, run_id: None };
    let request = socket::to_request(&json!({ "path": "/?token=1", "protocols": "vite-hmr", "cookie": "a=1" }), &address).unwrap();
    assert_eq!(request.uri(), "ws://localhost:5173/?token=1");
    assert_eq!(request.headers()["origin"], "http://localhost:5173");
    assert_eq!(request.headers()["sec-websocket-protocol"], "vite-hmr");
    assert_eq!(request.headers()["cookie"], "a=1");
    assert!(socket::to_request(&json!({ "path": "//elsewhere.test" }), &address).is_ok_and(|r| r.uri().host() == Some("localhost")));
}

#[tokio::test]
async fn what_the_page_has_not_taken_holds_up_the_rest() {
    let (replies, mut outbox) = mpsc::unbounded_channel();
    let page = page_stream::PageStream::new(3, replies);
    let bytes = vec![0; 1024 * 1024 + 1];
    let sending = tokio::spawn({ let page = page.clone(); async move { page.send_parts(&bytes).await } });
    let mut got = 0;
    while got < 1024 * 1024 {
        got += outbox.recv().await.unwrap().msg.body.len();
    }
    assert!(tokio::time::timeout(Duration::from_millis(50), outbox.recv()).await.is_err());
    page.taken(u64::MAX);
    assert_eq!(outbox.recv().await.unwrap().msg.body.len(), 1);
    sending.await.unwrap();
}
