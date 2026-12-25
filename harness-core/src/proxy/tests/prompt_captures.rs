//! The copy of each session's first prompt the proxy saves: both bodies, for an agent's first prompt
//! whose session it can name, and for nothing else.

use super::prompt_sizes::post;
use super::*;

type Saved = (String, String, String);

/// What a proxy relaying to an API that answers `ok` saves for each request sent with `send_requests`.
fn saved_by(trims: bool, send_requests: impl FnOnce(u16)) -> Vec<Saved> {
    let (upstream, _) = fake_upstream(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok");
    let (saves, saved) = mpsc::channel();
    let saves = std::sync::Mutex::new(saves);
    let save = move |session: &str, body_in: &[u8], body_out: &[u8]| {
        let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
        saves.lock().unwrap().send((session.to_string(), text(body_in), text(body_out))).unwrap();
    };
    let (port, served) = running_proxy_capturing("b", upstream, trims, Box::new(|_, _| {}), Box::new(save));
    send_requests(port);
    local_request(port, "POST", QUIT_PATH);
    served.join().unwrap();
    saved.try_iter().collect()
}

const IN: &str = r#"{"metadata":{"user_id":"user_ab_account_cd_session_5f0e-12"},"messages":[{"role":"user","content":"hi"}],"tools":[{"name":"Agent"},{"name":"Bash","input_schema":{}}]}"#;
const OUT: &str = r#"{"metadata":{"user_id":"user_ab_account_cd_session_5f0e-12"},"messages":[{"role":"user","content":"hi"}],"tools":[{"name":"Bash","input_schema":{}}]}"#;

#[test]
fn a_first_prompt_is_saved_as_it_came_in_and_as_it_was_sent_on_under_its_session() {
    let saved = saved_by(true, |port| assert!(post(port, "/v1/messages", IN).ends_with("ok")));
    assert_eq!(saved, [("5f0e-12".into(), IN.into(), OUT.into())]);
}

#[test]
fn the_session_comes_from_the_header_or_from_a_json_user_id() {
    let one = r#"{"messages":[{"role":"user","content":"hi"}],"tools":[{"name":"Bash","input_schema":{}}]}"#;
    let raw = format!("POST /v1/messages HTTP/1.1\r\nX-Claude-Code-Session-Id: from-header\r\ncontent-length: {}\r\n\r\n{one}", one.len());
    let saved = saved_by(false, |port| assert!(send(port, raw.as_bytes()).ends_with("ok")));
    assert_eq!(saved.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["from-header"]);
    let json_user = r#"{"metadata":{"user_id":"{\"device_id\":\"d\",\"session_id\":\"from-json\"}"},"messages":[{"role":"user","content":"hi"}],"tools":[{"name":"Bash","input_schema":{}}]}"#;
    let saved = saved_by(false, |port| assert!(post(port, "/v1/messages", json_user).ends_with("ok")));
    assert_eq!(saved.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["from-json"]);
}

#[test]
fn later_turns_token_counts_and_prompts_without_a_safe_session_are_not_saved() {
    let later = r#"{"metadata":{"user_id":"session_s"},"messages":[{"role":"user","content":"hi"},{"role":"assistant","content":"yo"}],"tools":[{"name":"Bash","input_schema":{}}]}"#;
    let unsafe_session = r#"{"metadata":{"user_id":"session_../x"},"messages":[{"role":"user","content":"hi"}],"tools":[{"name":"Bash","input_schema":{}}]}"#;
    let no_session = r#"{"messages":[{"role":"user","content":"hi"}],"tools":[{"name":"Bash","input_schema":{}}]}"#;
    for (target, body) in [("/v1/messages", later), ("/v1/messages/count_tokens", IN), ("/v1/messages", unsafe_session), ("/v1/messages", no_session)] {
        let saved = saved_by(true, |port| assert!(post(port, target, body).ends_with("ok"), "{body}"));
        assert_eq!(saved, [], "{target} {body}");
    }
}

#[test]
fn a_capture_is_written_beside_the_database_and_an_unwritable_one_is_passed_over() {
    let dir = std::env::temp_dir().join(format!("harness-proxy-captures-{}", std::process::id()));
    let captures = dir.join(PROMPT_CAPTURES);
    save_capture(&captures, "s1", b"in", b"out");
    let (path_in, path_out) = capture_paths(&captures, "s1");
    assert_eq!((std::fs::read(path_in).unwrap(), std::fs::read(path_out).unwrap()), (b"in".to_vec(), b"out".to_vec()));
    // Each copy is written under another name, then renamed: none of those names is left.
    let mut names: Vec<String> = std::fs::read_dir(&captures).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["s1.in.json", "s1.out.json"]);
    save_capture(&captures, "s1", b"compacted in", b"compacted out");
    let (path_in, path_out) = capture_paths(&captures, "s1");
    assert_eq!((std::fs::read(path_in).unwrap(), std::fs::read(path_out).unwrap()), (b"in".to_vec(), b"out".to_vec()), "a later prompt took its place");
    let blocked = dir.join("file");
    std::fs::write(&blocked, "").unwrap();
    save_capture(&blocked.join("captures"), "s1", b"in", b"out");
    std::fs::remove_dir_all(&dir).unwrap();
}
