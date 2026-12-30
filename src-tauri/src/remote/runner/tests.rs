use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::json;

use super::files::CHUNK;
use super::*;
use crate::agent::{self, RemoteRun};

const SECRET: &[u8] = b"a secret set on the repository";

/// Puts agent `name` on run `id`, with its report and session file in a folder of its own.
pub(super) fn on_run(name: &str, id: &str) -> (RunFiles, PathBuf) {
    static DATA: OnceLock<PathBuf> = OnceLock::new();
    let data = DATA.get_or_init(|| {
        let data = std::env::temp_dir().join(format!("harness-runner-tests-{}", std::process::id()));
        agent::init(&data);
        data
    });
    let folder = data.join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let run = RemoteRun { id: id.into(), transcript: folder.join("session.jsonl"), report: folder.join("report.md"), launch: json!({}), ..Default::default() };
    let _ = std::fs::remove_dir_all(data.join("agents").join(name));
    agent::start_remote(name, &harness_core::accounts::Login::main(), run, None).unwrap();
    (RunFiles::of(id).unwrap(), folder)
}

pub(super) fn append(file: &str, at: u64, body: &str) -> Msg {
    Msg::new(json!({ "op": "append", "file": file, "at": at }), body)
}

#[test]
fn a_runner_adds_to_its_tasks_files_from_where_this_mac_ends() {
    let (files, folder) = on_run("runner-adds", "run-adds");
    files.take(&append("transcript", 0, "one\n")).unwrap();
    files.take(&append("transcript", 4, "two\n")).unwrap();
    assert_eq!(std::fs::read_to_string(folder.join("session.jsonl")).unwrap(), "one\ntwo\n");
    assert_eq!(files.held()["transcript"], 8);
    assert!(files.take(&append("transcript", 4, "two\n")).is_err());
    assert!(files.take(&append("transcript", 20, "late\n")).is_err());
    files.take(&Msg::new(json!({ "op": "append", "file": "report" }), "done\n")).unwrap();
    assert_eq!(std::fs::read_to_string(folder.join("report.md")).unwrap(), "done\n");
}

#[test]
fn a_runner_is_refused_everything_else() {
    let (files, _) = on_run("runner-refused", "run-refused");
    let call = Msg::new(json!({ "op": "call", "cmd": "list_projects" }), []);
    let terminal = Msg::new(json!({ "op": "attach" }), []);
    let get = Msg::new(json!({ "op": "get", "path": "/" }), []);
    let offer = Msg::new(json!({ "op": "rtc" }), []);
    let other_files = ["inbox", "account", "../report", "pid"].map(|f| append(f, 0, "x"));
    for msg in [call, terminal, get, offer].iter().chain(&other_files) {
        assert!(files.take(msg).is_err(), "{}", msg.header);
    }
}

#[test]
fn a_run_that_ended_takes_nothing_more() {
    let (files, _) = on_run("runner-ended", "run-ended");
    agent::stop("json:runner-ended").unwrap();
    assert!(files.ended());
    assert!(files.take(&append("outbox", 0, "x")).is_err());
}

#[test]
fn a_runs_key_is_the_one_the_runner_makes() {
    // As github-runner/runner.test.js has it.
    assert_eq!(b64url(&run_public_key(SECRET, "run-key").unwrap()), "5tCg8UOapkyiZrOWvZNXEsCpZ6iCZnGoSdmvZFU1txQ");
}

#[test]
fn a_runner_gets_in_only_with_the_key_of_a_run_in_progress() {
    on_run("runner-key", "run-key");
    let hello = json!({ "run": "run-key", "has": { "inbox": 3 } }).to_string();
    let key = run_public_key(SECRET, "run-key").unwrap();
    assert_eq!(admit(SECRET, &key, hello.as_bytes()).map(|(_, has)| has.inbox), Ok(3));
    let another_runs = run_public_key(SECRET, "run-other").unwrap();
    assert!(admit(SECRET, &another_runs, hello.as_bytes()).is_err());
    let unknown = json!({ "run": "run-other" }).to_string();
    assert!(admit(SECRET, &another_runs, unknown.as_bytes()).is_err());
}

#[test]
fn a_runner_is_sent_the_session_it_resumes_then_the_inbox_past_what_it_has() {
    let (mut files, folder) = on_run("runner-sent", "run-sent");
    let agent_folder = files.folder.clone();
    std::fs::write(folder.join("session.jsonl"), "earlier\nwritten since\n").unwrap();
    std::fs::write(agent_folder.join("inbox.jsonl"), "first\nsecond\n").unwrap();
    files.run.transcript_start = 8;
    let mut has = Held { inbox: 6, ..Default::default() };
    let sent: Vec<(serde_json::Value, Vec<u8>)> = std::iter::from_fn(|| files.unsent(&mut has)).map(|m| (m.header["file"].clone(), m.body)).collect();
    assert_eq!(sent, [(json!("transcript"), b"earlier\n".to_vec()), (json!("inbox"), b"second\n".to_vec())]);
    assert_eq!((has.transcript, has.inbox), (8, 13));
}

/// Agent `name` on run `id` started with an attachments folder of its own, holding `images` (file name, bytes); and that
/// folder.
fn on_run_with_images(name: &str, id: &str, images: &[(&str, &[u8])]) -> (RunFiles, PathBuf) {
    let (mut files, folder) = on_run(name, id);
    let attachments = folder.join("attachments");
    std::fs::create_dir_all(&attachments).unwrap();
    for (name, bytes) in images {
        std::fs::write(attachments.join(name), bytes).unwrap();
    }
    files.run.launch["attachments"] = attachments.to_string_lossy().into();
    (files, attachments)
}

/// Each message `unsent` gives, as (op, file or image name, at, body).
fn all_unsent(files: &RunFiles, has: &mut Held) -> Vec<(String, String, u64, Vec<u8>)> {
    let text = |m: &Msg, key: &str| m.header[key].as_str().unwrap_or_default().to_string();
    std::iter::from_fn(|| files.unsent(has))
        .map(|m| {
            let named = if m.header["file"] == "image" || m.header["op"] == "image failed" { text(&m, "name") } else { text(&m, "file") };
            (text(&m, "op"), named, m.header["at"].as_u64().unwrap_or_default(), m.body)
        })
        .collect()
}

fn inbox_line(text: &str) -> String {
    json!({ "type": "user", "message": { "role": "user", "content": text } }).to_string() + "\n"
}

#[test]
fn the_images_a_tasks_first_message_names_go_before_it() {
    let (files, attachments) = on_run_with_images("runner-task-images", "run-task-images", &[("a1.png", b"first image"), ("b2.jpg", b"second")]);
    let folder = attachments.to_string_lossy();
    let first = inbox_line(&format!("Do this.\nImages that come with it; Read each one:\n- {folder}/a1.png\n- {folder}/b2.jpg\n- {folder}/a1.png\n"));
    std::fs::write(files.folder.join("inbox.jsonl"), &first).unwrap();
    let mut has = Held::default();
    let sent = all_unsent(&files, &mut has);
    let expected = [
        ("append", "a1.png", 0, b"first image".to_vec()),
        ("append", "b2.jpg", 0, b"second".to_vec()),
        ("append", "inbox", 0, first.clone().into_bytes()),
    ]
    .map(|(op, name, at, body)| (op.to_string(), name.to_string(), at, body));
    assert_eq!(sent, expected);
    assert_eq!(has.images["a1.png"], 11);
}

#[test]
fn an_image_named_in_a_later_message_goes_before_that_message() {
    let (files, attachments) = on_run_with_images("runner-later-image", "run-later-image", &[("c3.png", b"pasted")]);
    let inbox = files.folder.join("inbox.jsonl");
    std::fs::write(&inbox, inbox_line("first")).unwrap();
    let mut has = Held::default();
    assert_eq!(all_unsent(&files, &mut has).len(), 1);
    let later = inbox_line(&format!("Look at this:\n{}/c3.png", attachments.to_string_lossy()));
    std::fs::OpenOptions::new().append(true).open(&inbox).unwrap().write_all(later.as_bytes()).unwrap();
    let sent: Vec<_> = all_unsent(&files, &mut has).into_iter().map(|(_, name, at, _)| (name, at)).collect();
    assert_eq!(sent, [("c3.png".to_string(), 0), ("inbox".to_string(), inbox_line("first").len() as u64)]);
}

#[test]
fn a_new_connection_carries_on_partway_through_an_image() {
    let big = vec![7u8; CHUNK + 10];
    let (files, attachments) = on_run_with_images("runner-image-resume", "run-image-resume", &[("d4.png", &big)]);
    let line = inbox_line(&format!("{}/d4.png", attachments.to_string_lossy()));
    std::fs::write(files.folder.join("inbox.jsonl"), &line).unwrap();
    // As the runner says in its handshake: part of the image, none of the inbox.
    let mut has: Held = serde_json::from_value(json!({ "inbox": 0, "transcript": 0, "images": { "d4.png": CHUNK } })).unwrap();
    let sent: Vec<_> = all_unsent(&files, &mut has).into_iter().map(|(_, name, at, body)| (name, at, body.len())).collect();
    assert_eq!(sent, [("d4.png".to_string(), CHUNK as u64, 10), ("inbox".to_string(), 0, line.len())]);
}

#[test]
fn an_image_that_cannot_be_sent_is_named_with_why_and_the_message_still_goes() {
    let too_large = vec![0u8; crate::attachments::MAX + 1];
    let (files, attachments) = on_run_with_images("runner-image-failed", "run-image-failed", &[("big.png", &too_large), ("empty.png", b"")]);
    let folder = attachments.to_string_lossy();
    std::fs::write(attachments.parent().unwrap().join("outside.png"), b"not an attachment").unwrap();
    let line = inbox_line(&format!("{folder}/gone.png {folder}/big.png {folder}/empty.png {folder}/../outside.png {folder}/sub/e5.png"));
    std::fs::write(files.folder.join("inbox.jsonl"), &line).unwrap();
    let sent: Vec<_> = all_unsent(&files, &mut Held::default()).into_iter().map(|(op, name, _, body)| (op, name, body.len())).collect();
    let failed = |name: &str| ("image failed".to_string(), name.to_string(), 0);
    assert_eq!(sent, [failed("gone.png"), failed("big.png"), failed("empty.png"), ("append".to_string(), "inbox".to_string(), line.len())]);
}

#[test]
fn only_a_plain_file_name_counts_as_an_image() {
    for name in ["a.png", "0b-c_d.jpeg"] {
        assert!(images::is_plain_name(name), "{name}");
    }
    for name in ["", "a", ".png", "a.", "a..png", "a.b.png", "../a.png", "a/b.png", "a b.png"] {
        assert!(!images::is_plain_name(name), "{name}");
    }
}

#[test]
fn a_runner_asks_for_another_only_by_saying_its_ports_differ() {
    assert!(says_ports_differ(br#"{"run":"a","portsDiffer":true}"#));
    assert!(!says_ports_differ(br#"{"run":"a","has":{}}"#));
    assert!(!says_ports_differ(b"portsDiffer"));
}

#[test]
fn the_handshake_tells_an_admitted_runner_what_this_mac_holds_and_does_for_it() {
    let (files, _) = on_run("handshake-answer", "run-handshake-answer");
    let held = files.held();
    let admitted: Result<(RunFiles, Held), &str> = Ok((files, Held::default()));
    assert_eq!(handshake_answer(&admitted, false), json!({ "held": held, "servers": true, "automerge": true, "briefBoxes": true }));
    assert_eq!(handshake_answer(&admitted, true), json!({ "replaced": true }));
    assert_eq!(handshake_answer(&Err("No task."), false), json!({ "refused": "No task." }));
}

/// Agent `name` on run `id` of session `s1`, whose copies of the first request go to the folder also given.
fn on_run_with_captures(name: &str, id: &str) -> (RunFiles, PathBuf) {
    let (mut files, folder) = on_run(name, id);
    files.run.launch["session"] = "s1".into();
    files.run.prompt_captures = folder.join("prompt-captures");
    let captures = files.run.prompt_captures.clone();
    (files, captures)
}

fn prompt_copies(session: &str, before: serde_json::Value, body: impl Into<Vec<u8>>) -> Msg {
    Msg::new(json!({ "op": "prompt", "session": session, "before": before }), body)
}

#[test]
fn a_runners_copies_of_the_first_request_are_saved_once_where_this_macs_proxy_keeps_its_own() {
    let (files, captures) = on_run_with_captures("runner-prompt", "run-prompt");
    assert_eq!(files.held()["prompt"], false);
    files.take(&prompt_copies("s1", json!(6), "beforeafter")).unwrap();
    let saved = || ["s1.in.json", "s1.out.json"].map(|name| std::fs::read_to_string(captures.join(name)).unwrap());
    assert_eq!(saved(), ["before", "after"]);
    assert_eq!(files.held()["prompt"], true);
    files.take(&prompt_copies("s1", json!(1), "xy")).unwrap();
    assert_eq!(saved(), ["before", "after"], "the first copies stay");
}

#[test]
fn a_copy_of_the_request_as_it_came_in_alone_is_not_both_copies() {
    let (files, captures) = on_run_with_captures("runner-prompt-half", "run-prompt-half");
    std::fs::create_dir_all(&captures).unwrap();
    std::fs::write(captures.join("s1.in.json"), "before").unwrap();
    assert_eq!(files.held()["prompt"], false);
}

#[test]
fn copies_split_at_the_very_end_are_taken() {
    let (files, _) = on_run_with_captures("runner-prompt-end", "run-prompt-end");
    assert_eq!(files.take(&prompt_copies("s1", json!(2), "xy")), Ok(()));
}

#[test]
fn copies_of_another_session_badly_split_or_too_large_are_refused() {
    let (files, captures) = on_run_with_captures("runner-prompt-refused", "run-prompt-refused");
    let most = files::MOST_PROMPT_COPY;
    let refused = [
        ("another session", prompt_copies("s2", json!(1), "xy")),
        ("a path as session", prompt_copies("../s1", json!(1), "xy")),
        ("no session", Msg::new(json!({ "op": "prompt", "before": 1 }), "xy")),
        ("split past the end", prompt_copies("s1", json!(3), "xy")),
        ("a negative split", prompt_copies("s1", json!(-1), "xy")),
        ("no split", prompt_copies("s1", json!(null), "xy")),
        ("too large before", prompt_copies("s1", json!(most + 1), vec![b'x'; most + 2])),
        ("too large after", prompt_copies("s1", json!(1), vec![b'x'; most + 2])),
    ];
    for (why, msg) in &refused {
        assert!(files.take(msg).is_err(), "{why}");
    }
    assert!(!captures.exists());
    files.take(&prompt_copies("s1", json!(most), vec![b'x'; most * 2])).unwrap();
}

#[test]
fn a_run_saved_by_an_earlier_version_asks_for_no_copies_and_takes_none() {
    let (mut files, _) = on_run_with_captures("runner-prompt-old", "run-prompt-old");
    files.run.prompt_captures = PathBuf::new();
    assert_eq!(files.held()["prompt"], true);
    assert!(files.take(&prompt_copies("s1", json!(1), "xy")).is_err());
}
