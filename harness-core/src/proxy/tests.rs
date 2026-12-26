//! The proxy: what it cuts, how it reads and relays HTTP, and how it is started, stopped and switched.

use std::io::Cursor;
use std::sync::mpsc;

use serde_json::json;

use super::*;

mod prompt_captures;
mod first_prompt;
mod prompt_sizes;

/// The JSON `body` after `trim`.
fn trimmed_json(mut body: serde_json::Value) -> serde_json::Value {
    trim(&mut body);
    body
}

fn text(t: &str) -> serde_json::Value {
    json!({"type": "text", "text": t})
}

const EMAIL: &str = "<system-reminder>\nAs you answer the user's questions, you can use the following context:\n# userEmail\nThe user's email is a@b.c.\n</system-reminder>";
const ATTRIBUTION: &str = "<system-reminder>\nAttribution for git commits you create:\n- End with a line.\n</system-reminder>";

// trim

#[test]
fn the_email_and_attribution_reminders_go_and_the_cache_marker_moves_back() {
    let cached = json!({"type": "text", "text": ATTRIBUTION, "cache_control": {"type": "ephemeral"}});
    let body = json!({"messages": [{"role": "user", "content": [text("Hello"), text(EMAIL), cached]}]});
    let want = json!({"messages": [{"role": "user", "content": [{"type": "text", "text": "Hello", "cache_control": {"type": "ephemeral"}}]}]});
    assert_eq!(trimmed_json(body), want);
}

#[test]
fn a_reminder_that_only_mentions_the_email_stays() {
    let other = "<system-reminder>\nSomething else.\n# userEmail\n</system-reminder>";
    let body = json!({"messages": [{"role": "user", "content": [text(other), text("# userEmail\nnot a reminder")]}]});
    assert_eq!(trimmed_json(body.clone()), body);
}

#[test]
fn a_message_left_empty_gets_one_dot() {
    let body = json!({"messages": [
        {"role": "user", "content": [{"type": "text", "text": EMAIL, "cache_control": {"type": "ephemeral"}}]},
        {"role": "user", "content": ATTRIBUTION},
        {"role": "user", "content": "kept"},
    ]});
    let want = json!({"messages": [
        {"role": "user", "content": [{"type": "text", "text": "."}]},
        {"role": "user", "content": "."},
        {"role": "user", "content": "kept"},
    ]});
    assert_eq!(trimmed_json(body), want);
}

#[test]
fn blocks_without_text_and_messages_without_content_stay() {
    let body = json!({"messages": [
        {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t", "content": "out"}, {"type": "text", "text": 3}]},
        {"role": "user"},
        {"role": "user", "content": 7},
    ]});
    assert_eq!(trimmed_json(body.clone()), body);
}

#[test]
fn the_memory_index_goes_from_a_claude_md_reminder() {
    let reminder = "<system-reminder>\nContents of /a/CLAUDE.md (project instructions):\n\nRule one.\nContents of /m/MEMORY.md (user's auto-memory, persists across conversations):\n\n- [x](x.md) a memory\nContents of /b/CLAUDE.md (project instructions):\n\nRule two.\n</system-reminder>";
    let want = "<system-reminder>\nContents of /a/CLAUDE.md (project instructions):\n\nRule one.\nContents of /b/CLAUDE.md (project instructions):\n\nRule two.\n</system-reminder>";
    let body = json!({"messages": [{"role": "user", "content": [text(reminder)]}]});
    assert_eq!(trimmed_json(body)["messages"][0]["content"][0]["text"], want);
}

#[test]
fn a_memory_index_last_in_its_reminder_goes_up_to_the_reminder_end() {
    let reminder = "<system-reminder>\nContents of /a/CLAUDE.md (project instructions):\nRule.\nContents of /m/MEMORY.md (user's auto-memory, persists):\n- memory\n</system-reminder>\nAfter.";
    let want = "<system-reminder>\nContents of /a/CLAUDE.md (project instructions):\nRule.\n</system-reminder>\nAfter.";
    let body = json!({"messages": [{"role": "user", "content": reminder}]});
    assert_eq!(trimmed_json(body)["messages"][0]["content"], want);
}

#[test]
fn hook_output_agent_types_and_skills_go_and_the_environment_stays() {
    let context = "SessionStart:startup hook success: hello\nmore hook\nThe following skills are available for use with the Skill tool:\n- a skill\n# Environment\nPlatform: darwin\nAvailable agent types for the Agent tool:\n- agent\nSessionStart:startup says\nkept";
    let want = "# Environment\nPlatform: darwin\nSessionStart:startup says\nkept";
    let body = json!({"messages": [{"role": "system", "content": [text(context)]}]});
    assert_eq!(trimmed_json(body)["messages"][0]["content"][0]["text"], want);
}

#[test]
fn unused_tools_go() {
    let body = json!({"tools": [{"name": "Bash"}, {"name": "Agent"}, {"name": "Workflow"}, {"type": "web_search"}, {"name": "ScheduleWakeup"}, {"name": "ListAgents"}, {"name": "ReportFindings"}]});
    assert_eq!(trimmed_json(body), json!({"tools": [{"name": "Bash"}, {"type": "web_search"}]}));
}

#[test]
fn the_memory_section_goes_from_the_system_prompt() {
    let prompt = "Intro\n# Memory\nmemory rules\n## Sub heading\nmore\n# Environment\nenv\n# Memory notes\nkept";
    let body = json!({"system": [{"type": "text", "text": "billing"}, {"type": "text", "text": prompt}, {"type": "other"}]});
    let want = json!({"system": [{"type": "text", "text": "billing"}, {"type": "text", "text": "Intro\n# Environment\nenv\n# Memory notes\nkept"}, {"type": "other"}]});
    assert_eq!(trimmed_json(body), want);
}

#[test]
fn a_body_of_another_shape_stays() {
    for body in [json!({"system": "a string", "messages": "x", "tools": 1}), json!([1, 2]), json!(null)] {
        assert_eq!(trimmed_json(body.clone()), body);
    }
}

#[test]
fn keys_keep_the_order_they_came_in() {
    let mut body: serde_json::Value = serde_json::from_str(r#"{"z":1,"model":"m","a":{"y":1,"b":2}}"#).unwrap();
    trim(&mut body);
    assert_eq!(serde_json::to_string(&body).unwrap(), r#"{"z":1,"model":"m","a":{"y":1,"b":2}}"#);
}

// http: reading requests

fn read(raw: &[u8]) -> Result<Request, String> {
    read_request(&mut Cursor::new(raw.to_vec()))
}

#[test]
fn a_request_with_a_length_is_read_whole() {
    let request = read(b"POST /v1/messages?beta=true HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\nx-api: k:v\r\n\r\nhello").unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.target, "/v1/messages?beta=true");
    assert_eq!(request.headers, [("Host".to_string(), "x".to_string()), ("Content-Length".into(), "5".into()), ("x-api".into(), "k:v".into())]);
    assert_eq!(request.body, b"hello");
}

#[test]
fn a_request_with_no_length_has_no_body() {
    assert_eq!(read(b"GET / HTTP/1.1\r\n\r\nignored").unwrap().body, b"");
}

#[test]
fn a_chunked_request_is_decoded() {
    let raw = b"POST / HTTP/1.1\r\ntransfer-encoding: Chunked\r\n\r\n5;ext=1\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
    assert_eq!(read(raw).unwrap().body, b"hello world");
}

#[test]
fn a_bad_request_is_refused() {
    let long = [b"GET / HTTP/1.1\r\nx: ".as_slice(), &vec![b'a'; 70 * 1024]].concat();
    let cases: [(&[u8], &str); 8] = [
        (b"GET / HTTP/1.1\r\n", "closed before the head ended"),
        (&long, "too long"),
        (b"\xff\xfe / HTTP/1.1\r\n\r\n", "utf-8"),
        (b"GET\r\n\r\n", "No request line"),
        (b"POST / HTTP/1.1\r\ncontent-length: lots\r\n\r\n", "Bad content-length"),
        (b"POST / HTTP/1.1\r\ncontent-length: 9\r\n\r\nshort", "fill whole buffer"),
        (b"POST / HTTP/1.1\r\ntransfer-encoding: chunked\r\n\r\nzz\r\n", "Bad chunk size"),
        (b"POST / HTTP/1.1\r\ntransfer-encoding: chunked\r\n\r\n9\r\nshort", "fill whole buffer"),
    ];
    for (raw, want) in cases {
        let err = read(raw).unwrap_err();
        assert!(err.contains(want), "{err} should say {want}");
    }
}

#[test]
fn a_request_read_fails_when_the_stream_fails() {
    struct Failing;
    impl Read for Failing {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("broken"))
        }
    }
    assert_eq!(read_request(&mut Failing).unwrap_err(), "broken");
    let mut chunked = Cursor::new(b"POST / HTTP/1.1\r\ntransfer-encoding: chunked\r\n\r\n".to_vec()).chain(Failing);
    assert_eq!(read_request(&mut chunked).unwrap_err(), "broken");
}

#[test]
fn a_plain_reply_has_its_length_and_closes() {
    let reply = String::from_utf8(plain_reply(502, "Bad Gateway", "oops")).unwrap();
    assert_eq!(reply, "HTTP/1.1 502 Bad Gateway\r\ncontent-type: text/plain\r\ncontent-length: 4\r\nconnection: close\r\n\r\noops");
}

// http: relaying

/// A server on a free port that reads one request, sends it back on the channel, and answers with `reply`.
fn fake_upstream(reply: &'static [u8]) -> (Upstream, mpsc::Receiver<Request>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sent, received) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        if let Ok(request) = read_request(&mut stream) {
            let _ = sent.send(request);
        }
        let _ = stream.write_all(reply);
    });
    (Upstream { host: "127.0.0.1".into(), port, tls: false }, received)
}

/// A port nothing listens on.
fn closed_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn request(target: &str, body: &[u8]) -> Request {
    let headers = [("Host", "localhost"), ("Content-Length", "1"), ("Connection", "keep-alive"), ("Keep-Alive", "5"), ("Transfer-Encoding", "x"), ("Proxy-Connection", "x"), ("x-api-key", "k")];
    Request { method: "POST".into(), target: target.into(), headers: headers.map(|(n, v)| (n.into(), v.into())).to_vec(), body: body.to_vec() }
}

#[test]
fn a_request_is_relayed_with_its_own_headers_and_the_reply_comes_back_closing() {
    let (upstream, received) = fake_upstream(b"HTTP/1.1 200 OK\r\nConnection: keep-alive\r\nkeep-alive: timeout=5\r\ncontent-type: text/event-stream\r\n\r\ndata: 1\n\ndata: 2\n\n");
    let mut client = Vec::new();
    relay(&request("/v1/messages", b"{}"), &upstream, &mut client).unwrap();
    assert_eq!(String::from_utf8(client).unwrap(), "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\ndata: 1\n\ndata: 2\n\n");
    let sent = received.recv().unwrap();
    let want = [("host", "127.0.0.1"), ("x-api-key", "k"), ("content-length", "2"), ("connection", "close")];
    assert_eq!(sent.headers, want.map(|(n, v)| (n.to_string(), v.to_string())));
    assert_eq!(sent.body, b"{}");
}

#[test]
fn a_relay_fails_when_the_api_cannot_be_reached_or_answers_badly() {
    let unreachable = Upstream { host: "127.0.0.1".into(), port: closed_port(), tls: false };
    let (no_head, _) = fake_upstream(b"HTTP/1.1 200 OK\r\n");
    let (bad_head, _) = fake_upstream(b"HTTP/1.1 200 \xff\r\n\r\n");
    for upstream in [unreachable, no_head, bad_head] {
        let mut client = Vec::new();
        assert!(relay(&request("/", b""), &upstream, &mut client).is_err());
        assert!(client.is_empty());
    }
}

#[test]
fn a_relay_over_tls_fails_on_a_server_that_does_not_speak_it() {
    // Answers at once, without waiting for the handshake it cannot read.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let upstream = Upstream { host: "127.0.0.1".into(), port: listener.local_addr().unwrap().port(), tls: true };
    std::thread::spawn(move || listener.accept().unwrap().0.write_all(b"HTTP/1.1 200 OK\r\n\r\n"));
    assert!(relay(&request("/", b""), &upstream, &mut Vec::new()).is_err());
}

#[test]
fn the_api_is_reached_over_tls_on_443() {
    let api = Upstream::anthropic();
    assert_eq!((api.host.as_str(), api.port, api.tls), ("api.anthropic.com", 443, true));
}

// proxy: the switch

#[test]
fn trimming_is_on_until_turned_off() {
    let c = db::open(":memory:").unwrap();
    assert!(enabled(&c).unwrap());
    set_enabled(&c, false).unwrap();
    assert!(!enabled(&c).unwrap());
    set_enabled(&c, true).unwrap();
    assert!(enabled(&c).unwrap());
}

#[test]
fn the_proxy_reads_the_switch_from_the_database_and_trims_when_it_cannot() {
    let dir = std::env::temp_dir().join(format!("harness-proxy-switch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("harness.db");
    assert!(trims(&path), "no database");
    set_enabled(&db::open(&path).unwrap(), false).unwrap();
    assert!(!trims(&path));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_settings_database_is_the_apps() {
    let path = settings_db();
    assert!(path.ends_with(format!("Library/Application Support/{}/harness.db", crate::identifier())), "{path:?}");
}

#[test]
fn a_debug_build_uses_its_own_port() {
    assert_eq!(port(), 47818);
}

// proxy: starting and stopping

#[test]
fn a_build_is_told_by_its_size_and_time() {
    let file = std::env::temp_dir().join(format!("harness-proxy-build-{}", std::process::id()));
    std::fs::write(&file, b"four").unwrap();
    let build = build_of(&file).unwrap();
    assert!(build.starts_with("4-") && build[2..].parse::<u128>().unwrap() > 0, "{build}");
    std::fs::remove_file(&file).unwrap();
    assert_eq!(build_of(&file), None);
}

#[test]
fn a_test_binary_has_no_proxy_to_start() {
    assert_eq!(ensure(), None);
}

#[test]
fn spawn_starts_a_binary_and_fails_on_a_missing_one() {
    assert_eq!(spawn(Path::new("/usr/bin/true")), Some(()));
    assert_eq!(spawn(Path::new("/no/such/binary")), None);
}

#[test]
fn a_port_is_bound_once_it_is_free_and_not_while_it_is_taken() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    assert!(bind(port, Duration::ZERO).is_none());
    let freed = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        drop(taken);
    });
    assert!(bind(port, Duration::from_secs(5)).is_some());
    freed.join().unwrap();
}

/// A proxy of build `build` serving on a free port, sending requests to `upstream`, trimming when `trims` says so.
fn running_proxy(build: &str, upstream: Upstream, trims: bool) -> (u16, std::thread::JoinHandle<()>) {
    running_proxy_sizing(build, upstream, trims, Box::new(|_, _| {}))
}

/// `running_proxy`, handing each prompt's size to `prompt_size`.
fn running_proxy_sizing(build: &str, upstream: Upstream, trims: bool, prompt_size: Box<dyn Fn(usize, usize) + Send + Sync>) -> (u16, std::thread::JoinHandle<()>) {
    running_proxy_capturing(build, upstream, trims, prompt_size, Box::new(|_, _, _| {}))
}

/// `running_proxy_sizing`, also handing each first prompt's session and bodies to `save_prompt`.
fn running_proxy_capturing(
    build: &str,
    upstream: Upstream,
    trims: bool,
    prompt_size: Box<dyn Fn(usize, usize) + Send + Sync>,
    save_prompt: SavePrompt,
) -> (u16, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let proxy = Proxy { build: build.into(), upstream, trims: Box::new(move || trims), prompt_size, save_prompt };
    (port, std::thread::spawn(move || serve(listener, Arc::new(proxy))))
}

fn nowhere() -> Upstream {
    Upstream { host: "127.0.0.1".into(), port: closed_port(), tls: false }
}

/// What `raw`, sent to the proxy on `port`, gets back.
fn send(port: u16, raw: &[u8]) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.write_all(raw).unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply
}

#[test]
fn the_proxy_answers_with_its_build_and_stops_when_asked() {
    let (port, served) = running_proxy("b1", nowhere(), true);
    assert_eq!(local_request(port, "GET", STATUS_PATH).as_deref(), Some("b1"));
    assert_eq!(local_request(port, "POST", QUIT_PATH).as_deref(), Some(""));
    served.join().unwrap();
    assert_eq!(local_request(port, "GET", STATUS_PATH), None);
}

#[test]
fn the_proxy_refuses_a_bad_request_and_says_when_the_api_is_out_of_reach() {
    let (port, served) = running_proxy("b", nowhere(), true);
    assert!(send(port, b"GET\r\n\r\n").starts_with("HTTP/1.1 400 Bad Request\r\n"));
    assert!(send(port, b"GET /v1/models HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 502 Bad Gateway\r\n"));
    local_request(port, "POST", QUIT_PATH);
    served.join().unwrap();
}

/// What the API gets when a session sends `body` to `target` through a proxy that `trims` or not.
fn relayed_body(target: &str, body: &str, trims: bool) -> String {
    let (upstream, received) = fake_upstream(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok");
    let (port, served) = running_proxy("b", upstream, trims);
    let raw = format!("POST {target} HTTP/1.1\r\ncontent-length: {}\r\n\r\n{body}", body.len());
    assert_eq!(send(port, raw.as_bytes()), "HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok");
    local_request(port, "POST", QUIT_PATH);
    served.join().unwrap();
    String::from_utf8(received.recv().unwrap().body).unwrap()
}

#[test]
fn the_proxy_trims_a_messages_request_only_while_its_switch_is_on() {
    let body = r#"{"tools":[{"name":"Agent"},{"name":"Bash"}]}"#;
    assert_eq!(relayed_body("/v1/messages?beta=true", body, true), r#"{"tools":[{"name":"Bash"}]}"#);
    assert_eq!(relayed_body("/v1/messages", body, false), body);
}

#[test]
fn only_messages_and_token_count_requests_whose_body_is_json_are_trimmed() {
    let tools = r#"{"tools":[{"name":"Agent"}]}"#;
    let request = |method: &str, target: &str, body: &str| Request { method: method.into(), target: target.into(), headers: vec![], body: body.into() };
    assert_eq!(trimmed(request("POST", "/v1/messages/count_tokens", tools)).body, br#"{"tools":[]}"#);
    for untouched in [request("GET", "/v1/messages", tools), request("POST", "/v1/models", tools), request("POST", "/v1/messages", "not json")] {
        assert_eq!(trimmed(untouched.clone()), untouched);
    }
}

#[test]
fn ensure_keeps_a_proxy_of_the_same_build() {
    let (port, served) = running_proxy("same", nowhere(), true);
    let url = ensure_with(port, "same", Duration::ZERO, || panic!("started another"));
    assert_eq!(url, Some(format!("http://127.0.0.1:{port}")));
    local_request(port, "POST", QUIT_PATH);
    served.join().unwrap();
}

#[test]
fn ensure_leaves_a_port_another_server_holds() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = read_request(&mut stream);
        let _ = stream.write_all(&plain_reply(404, "Not Found", "no"));
    });
    assert_eq!(ensure_with(port, "b", Duration::ZERO, || panic!("started a proxy")), None);
}

#[test]
fn ensure_replaces_a_proxy_of_another_build() {
    let (port, old) = running_proxy("old", nowhere(), true);
    let mut new = None;
    let url = ensure_with(port, "new", Duration::from_secs(5), || {
        old.join().unwrap();
        let listener = bind(port, Duration::from_secs(5))?;
        let proxy = Proxy { build: "new".into(), upstream: nowhere(), trims: Box::new(|| true), prompt_size: Box::new(|_, _| {}), save_prompt: Box::new(|_, _, _| {}) };
        new = Some(std::thread::spawn(move || serve(listener, Arc::new(proxy))));
        Some(())
    });
    assert_eq!(url, Some(format!("http://127.0.0.1:{port}")));
    local_request(port, "POST", QUIT_PATH);
    new.unwrap().join().unwrap();
}

#[test]
fn ensure_gives_up_when_the_proxy_does_not_start_or_never_answers() {
    assert_eq!(ensure_with(closed_port(), "b", Duration::from_secs(5), || None), None);
    assert_eq!(ensure_with(closed_port(), "b", Duration::from_millis(120), || Some(())), None);
}

#[test]
fn ensure_starts_the_harness_command_beside_the_app() {
    let dir = std::env::temp_dir().join(format!("harness-proxy-beside-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let app = dir.join("harness");
    assert_eq!(ensure_beside(app.clone(), closed_port(), Duration::ZERO), None, "no harness-command");
    // A stand-in that starts but never serves.
    let command = dir.join("harness-command");
    std::fs::write(&command, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&command, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(ensure_beside(app, closed_port(), Duration::from_millis(120)), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_proxy_command_serves_as_its_own_build_until_asked_to_stop() {
    let exe = std::env::current_exe().unwrap();
    let port = closed_port();
    let served = std::thread::spawn({
        let exe = exe.clone();
        move || serve_as(Some(exe), port, Duration::from_secs(5))
    });
    let build = build_of(&exe).unwrap();
    assert_eq!(ensure_with(port, &build, Duration::from_secs(5), || Some(())), Some(format!("http://127.0.0.1:{port}")));
    local_request(port, "POST", QUIT_PATH);
    assert_eq!(served.join().unwrap(), 0);
}

#[test]
fn the_proxy_command_fails_without_its_binary_or_its_port() {
    assert_eq!(serve_as(None, closed_port(), Duration::ZERO), 1);
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    assert_eq!(serve_as(Some(std::env::current_exe().unwrap()), taken.local_addr().unwrap().port(), Duration::ZERO), 1);
}

#[test]
fn the_proxy_command_serves_a_runner_on_the_port_it_names_and_refuses_other_arguments() {
    let captures = std::env::temp_dir().join(format!("harness-proxy-runner-{}", std::process::id()));
    let port = closed_port();
    let args = ["--port", &port.to_string(), "--captures", captures.to_str().unwrap()].map(String::from);
    let served = std::thread::spawn(move || serve_cli(&args));
    let build = build_of(&std::env::current_exe().unwrap()).unwrap();
    assert_eq!(ensure_with(port, &build, Duration::from_secs(5), || Some(())), Some(format!("http://127.0.0.1:{port}")));
    local_request(port, "POST", QUIT_PATH);
    assert_eq!(served.join().unwrap(), 0);
    for wrong in [&["--port", "1"][..], &["--port", "x", "--captures", "/tmp"], &["--captures", "/tmp", "--port", "1"], &["--port", "1", "--capture", "/tmp"], &["--prt", "1", "--captures", "/tmp"]] {
        assert_eq!(serve_cli(&wrong.iter().map(|a| a.to_string()).collect::<Vec<_>>()), 2, "{wrong:?}");
    }
}

#[test]
fn a_runners_proxy_command_fails_without_its_binary() {
    assert_eq!(serve_on_runner(None, closed_port(), std::env::temp_dir(), Duration::ZERO), 1);
}

#[test]
fn the_proxy_command_without_arguments_serves_the_apps_port_and_fails_while_it_is_taken() {
    let _taken = TcpListener::bind(("127.0.0.1", port()));
    assert_eq!(serve_cli(&[]), 1);
}

#[test]
fn a_runners_proxy_always_trims_and_keeps_the_copies_in_the_folder_it_is_given() {
    let captures = std::env::temp_dir().join(format!("harness-proxy-runner-copies-{}", std::process::id()));
    let proxy = runner_proxy("b".into(), captures.clone());
    assert!((proxy.trims)());
    (proxy.prompt_size)(2, 1);
    (proxy.save_prompt)("s1", b"in", b"out");
    let (path_in, path_out) = capture_paths(&captures, "s1");
    assert_eq!([path_in, path_out].map(|p| std::fs::read_to_string(p).unwrap()), ["in", "out"]);
    std::fs::remove_dir_all(&captures).unwrap();
}

#[test]
fn a_stopped_proxy_finishes_the_requests_it_is_relaying() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let upstream = Upstream { host: "127.0.0.1".into(), port: listener.local_addr().unwrap().port(), tls: false };
    let (asked, wait_for_ask) = mpsc::channel();
    let (go, wait_for_go) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_request(&mut stream).unwrap();
        asked.send(()).unwrap();
        wait_for_go.recv().unwrap();
        stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 4\r\n\r\nslow").unwrap();
    });
    let (port, served) = running_proxy("b", upstream, false);
    let slow = std::thread::spawn(move || send(port, b"GET /v1/models HTTP/1.1\r\n\r\n"));
    wait_for_ask.recv().unwrap();
    local_request(port, "POST", QUIT_PATH);
    std::thread::sleep(Duration::from_millis(150));
    assert!(!served.is_finished(), "stopped with a request in flight");
    go.send(()).unwrap();
    assert!(slow.join().unwrap().ends_with("\r\n\r\nslow"));
    served.join().unwrap();
}
