use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::json;

use super::*;
use crate::agent::{self, RemoteRun};

const SECRET: &[u8] = b"a secret set on the repository";

/// Puts agent `name` on run `id`, with its report and session file in a folder of its own.
fn on_run(name: &str, id: &str) -> (RunFiles, PathBuf) {
    static DATA: OnceLock<PathBuf> = OnceLock::new();
    let data = DATA.get_or_init(|| {
        let data = std::env::temp_dir().join(format!("harness-runner-tests-{}", std::process::id()));
        agent::init(&data);
        data
    });
    let folder = data.join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let run = RemoteRun {
        id: id.into(),
        outbox_start: 0,
        errors_start: 0,
        transcript_start: 0,
        transcript: folder.join("session.jsonl"),
        report: folder.join("report.md"),
        launch: json!({}),
    };
    agent::save_remote_run(&format!("json:{name}"), &run).unwrap();
    (RunFiles::of(id).unwrap(), folder)
}

fn append(file: &str, at: u64, body: &str) -> Msg {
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
    let agent_folder = agent::agent_of_run("run-sent").unwrap().1;
    std::fs::write(folder.join("session.jsonl"), "earlier\nwritten since\n").unwrap();
    std::fs::write(agent_folder.join("inbox.jsonl"), "first\nsecond\n").unwrap();
    files.run.transcript_start = 8;
    let mut has = Held { inbox: 6, transcript: 0 };
    let sent: Vec<(serde_json::Value, Vec<u8>)> = std::iter::from_fn(|| files.unsent(&mut has)).map(|m| (m.header["file"].clone(), m.body)).collect();
    assert_eq!(sent, [(json!("transcript"), b"earlier\n".to_vec()), (json!("inbox"), b"second\n".to_vec())]);
    assert_eq!((has.transcript, has.inbox), (8, 13));
}
