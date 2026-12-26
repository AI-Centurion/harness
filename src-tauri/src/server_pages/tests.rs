use std::time::Duration;

use axum::body::{to_bytes, Body, Bytes};
use axum::extract::ws::{Message, WebSocketUpgrade};
use axum::extract::Request;
use axum::response::Response;
use axum::routing::any;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};

use super::listener::server_part;
use super::*;

const PAGE: &str = "http://web.localhost:7000";

fn server(url: &str) -> Server {
    Server { url: url.into(), ..Default::default() }
}

fn on_runner(address: &str) -> Server {
    Server { url: format!("{PAGE}/app"), run_id: Some("run-1".into()), runner_address: Some(address.into()), ..Default::default() }
}

fn header_map(pairs: &[(&'static str, &str)]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (name, value) in pairs {
        headers.append(*name, HeaderValue::from_str(value).unwrap());
    }
    headers
}

#[test]
fn only_a_servers_own_name_at_this_port_is_served() {
    assert_eq!(server_part("web.localhost:7000", 7000), Some("web"));
    for host in ["localhost:7000", "127.0.0.1:7000", ".localhost:7000", "web.localhost:7001", "web.localhost", "a.web.localhost:7000", "web.example.com:7000", "web.localhost.example.com:7000", ""] {
        assert_eq!(server_part(host, 7000), None, "{host}");
    }
}

#[test]
fn a_servers_address_is_the_one_on_its_own_machine() {
    let runner = Address::of(&on_runner("https://localhost:5173")).unwrap();
    assert_eq!((runner.origin().as_str(), runner.run_id.as_deref()), ("https://localhost:5173", Some("run-1")));
    assert_eq!(Address::of(&server("http://0.0.0.0:3000/x")).unwrap().origin(), "http://localhost:3000");
    assert_eq!(Address::of(&server("http://localhost/x")).unwrap().authority(), "localhost");
    assert_eq!(Address::of(&server("https://example.com/")), None);
    assert_eq!(Address::of(&on_runner("http://192.168.1.1:80")), None);
}

#[test]
fn a_server_sees_its_own_address_and_other_sites_as_they_are() {
    let address = Address::of(&on_runner("http://localhost:5173")).unwrap();
    let mut headers = header_map(&[("host", "web.localhost:7000"), ("origin", PAGE), ("referer", "http://web.localhost:7000/a?b"), ("connection", "keep-alive, x-hop"), ("x-hop", "1"), ("cookie", "a=1")]);
    to_server(&mut headers, &address, PAGE);
    assert_eq!(headers, header_map(&[("host", "localhost:5173"), ("origin", "http://localhost:5173"), ("referer", "http://localhost:5173/a?b"), ("cookie", "a=1")]));
    let mut foreign = header_map(&[("origin", "https://evil.example"), ("referer", "http://web.localhost:70001/")]);
    to_server(&mut foreign, &address, PAGE);
    assert_eq!((&foreign["origin"], &foreign["referer"]), (&HeaderValue::from_static("https://evil.example"), &HeaderValue::from_static("http://web.localhost:70001/")));
}

#[test]
fn a_page_sees_the_server_at_the_pages_address_with_cookies_of_its_own() {
    let address = Address::of(&on_runner("http://localhost:5173")).unwrap();
    let mut headers = header_map(&[
        ("location", "http://localhost:5173/login"),
        ("access-control-allow-origin", "http://localhost:5173"),
        ("set-cookie", "a=1; Domain=localhost; Path=/; HttpOnly"),
        ("set-cookie", "b=domain=2; path=/;domain = .localhost"),
    ]);
    to_page(&mut headers, &address, PAGE);
    assert_eq!(
        headers,
        header_map(&[("location", "http://web.localhost:7000/login"), ("access-control-allow-origin", PAGE), ("set-cookie", "a=1; Path=/; HttpOnly"), ("set-cookie", "b=domain=2; path=/")])
    );
    let mut elsewhere = header_map(&[("location", "https://accounts.example/?next=http://localhost:5173/")]);
    to_page(&mut elsewhere, &address, PAGE);
    assert_eq!(elsewhere["location"], "https://accounts.example/?next=http://localhost:5173/");
}

/// Starts `router` on this Mac; gives its address, and passes one request to it.
async fn started(router: Router) -> Address {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await });
    Address { https: false, host: "127.0.0.1".into(), port, run_id: None }
}

async fn passed(address: &Address, request: Request) -> Response {
    let socket = TcpStream::connect(("127.0.0.1", address.port)).await.unwrap();
    exchange(Box::new(socket), address, PAGE, request).await.unwrap()
}

#[test]
fn an_upload_and_its_answer_arrive_whole_and_events_as_they_are_sent() {
    tauri::async_runtime::block_on(async {
        let events = || async {
            let first = futures_util::stream::once(async { Ok::<_, std::io::Error>(Bytes::from("data: 1\n\n")) });
            Body::from_stream(first.chain(futures_util::stream::pending()))
        };
        let address = started(Router::new().route("/echo", any(|body: Body| async { body })).route("/events", any(events))).await;
        let upload = vec![7u8; 3 * 1024 * 1024];
        let answer = passed(&address, Request::post("/echo").body(Body::from(upload.clone())).unwrap()).await;
        assert!(to_bytes(answer.into_body(), usize::MAX).await.unwrap() == upload);
        let answer = passed(&address, Request::get("/events").body(Body::empty()).unwrap()).await;
        let first = tokio::time::timeout(Duration::from_secs(5), answer.into_body().into_data_stream().next()).await.unwrap();
        assert_eq!(first.unwrap().unwrap(), "data: 1\n\n");
    });
}

#[test]
fn a_websocket_carries_messages_both_ways() {
    tauri::async_runtime::block_on(async {
        let echo = |ws: WebSocketUpgrade| async {
            ws.on_upgrade(|mut socket| async move {
                while let Some(Ok(Message::Text(text))) = socket.recv().await {
                    let _ = socket.send(Message::Text(format!("again {text}").into())).await;
                }
            })
        };
        let address = started(Router::new().route("/ws", any(echo))).await;
        let to = address.clone();
        let proxy = started(Router::new().fallback(move |request: Request| async move { passed(&to, request).await })).await;
        let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{}/ws", proxy.port)).await.unwrap();
        socket.send("reload".into()).await.unwrap();
        assert_eq!(socket.next().await.unwrap().unwrap().into_text().unwrap(), "again reload");
    });
}
