use super::*;

#[test]
fn an_image_record_does_not_push_earlier_records_out_of_the_tail() {
    let dir = std::env::temp_dir().join(format!("harness-tail-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let small = |n: usize| serde_json::json!({"type": "user", "n": n}).to_string();
    let image = serde_json::json!({"type": "user", "n": 3, "data": "A".repeat(1024 * 1024)}).to_string();
    let text = [small(0), small(1), small(2), image, small(4)].join("\n") + "\n";
    let path = dir.join("t.jsonl");
    std::fs::write(&path, text).unwrap();
    let got = read_tail(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got.iter().map(|v| v["n"].as_u64().unwrap()).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
}

#[test]
fn an_unanswered_question_is_read_whole() {
    let dir = std::env::temp_dir().join(format!("harness-asked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let record = serde_json::json!({
        "type": "assistant",
        "timestamp": "2026-01-02T00:00:00.000Z",
        "message": {"model": "claude-opus", "stop_reason": "tool_use", "content": [{"type": "tool_use", "name": "AskUserQuestion", "input": {"questions": [
            {"question": "Pick a colour?", "header": "Colour", "multiSelect": false, "options": [{"label": "Red", "description": "warm"}, {"label": "Blue", "description": "cool"}]},
            {"question": "Pick fruits?", "header": "Fruit", "multiSelect": true, "options": [{"label": "Apple"}, {"label": "Pear"}]}
        ]}}]}
    });
    std::fs::write(dir.join("s.jsonl"), format!("{record}\n")).unwrap();
    let (_, _, asking, question, asked, ..) = read_transcript(&dir, "s").unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(asking);
    assert_eq!(question.as_deref(), Some("Pick a colour?"));
    let asked = asked.unwrap();
    assert_eq!(asked.time, "2026-01-02T00:00:00.000Z");
    let q = &asked.questions;
    assert_eq!((q.len(), q[0].header.as_str(), q[0].multi_select, q[1].multi_select), (2, "Colour", false, true));
    assert_eq!((q[0].options[1].label.as_str(), q[0].options[1].description.as_str()), ("Blue", "cool"));
    assert_eq!((q[1].options[0].label.as_str(), q[1].options[0].description.as_str()), ("Apple", ""));
}

#[test]
fn a_pending_secret_request_is_asking() {
    let dir = std::env::temp_dir().join(format!("harness-secret-asked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let record = serde_json::json!({"type": "assistant", "message": {"model": "claude-opus", "stop_reason": "tool_use", "content": [
        {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "'/Applications/Harness.app/Contents/MacOS/harness' secret request KEY \"for the API\""}}]}});
    std::fs::write(dir.join("s.jsonl"), format!("{record}\n")).unwrap();
    let (_, asking, asked, _) = turn(&dir, "s");
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(asking);
    assert!(asked.is_none());
}

#[test]
fn a_queue_worker_turn_gives_its_unanswered_question() {
    let dir = std::env::temp_dir().join(format!("harness-worker-asked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // The records a queue researcher's transcript holds while its tabbed question shows in its terminal.
    let question = |q: &str, h: &str| serde_json::json!({"question": q, "header": h, "multiSelect": false, "options": [
        {"label": "Files on a volume (Recommended)", "description": "The phases stay as they are."},
        {"label": "Straight into Postgres", "description": "Each phase is rewritten to read and write tables."}]});
    let records = [
        serde_json::json!({"type": "assistant", "isSidechain": false, "timestamp": "2026-12-10T02:31:23.463Z",
            "message": {"model": "claude-opus-5-5", "stop_reason": null, "content": [{"type": "thinking", "thinking": ""}]}}),
        serde_json::json!({"type": "assistant", "isSidechain": false, "timestamp": "2026-12-10T02:31:31.154Z",
            "message": {"model": "claude-opus-5-5", "stop_reason": null, "content": [{"type": "tool_use", "id": "toolu_1", "name": "AskUserQuestion",
                "input": {"questions": [question("Where should results go?", "Record"), question("What starts a run?", "Trigger"), question("Who keeps the inputs?", "Hand inputs")]}}]}}),
        serde_json::json!({"type": "tools-used", "tools": ["Bash", "AskUserQuestion"]}),
    ];
    let text: String = records.iter().map(|r| format!("{r}\n")).collect();
    std::fs::write(dir.join("s.jsonl"), text).unwrap();
    let (_, asking, asked, _) = turn(&dir, "s");
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(asking);
    let asked = asked.unwrap();
    assert_eq!(asked.questions.iter().map(|q| q.header.as_str()).collect::<Vec<_>>(), ["Record", "Trigger", "Hand inputs"]);
    assert!(!asked.screen);
}

#[test]
fn an_answered_question_stays_in_the_log() {
    let call = serde_json::json!({
        "type": "assistant", "uuid": "a",
        "message": {"content": [{"type": "tool_use", "id": "t1", "name": "AskUserQuestion", "input": {"questions": [
            {"question": "Pick a colour?", "header": "Colour", "multiSelect": false, "options": [{"label": "Red"}, {"label": "Blue"}]}
        ]}}]}
    });
    let result = serde_json::json!({
        "type": "user", "uuid": "b",
        "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "Your questions have been answered: \"Pick a colour?\"=\"Blue\"."}]},
        "toolUseResult": {"answers": {"Pick a colour?": "Blue"}}
    });
    // Unanswered: the page's question card shows it, so the log holds nothing.
    assert!(log_lines(&call, &HashMap::new()).is_empty());
    let results = HashMap::from([("t1", &result)]);
    let got = serde_json::to_value(log_lines(&call, &results)).unwrap();
    assert_eq!(got, serde_json::json!([{"key": "a:0", "time": null, "kind": "answered",
        "questions": [{"header": "Colour", "question": "Pick a colour?", "answer": "Blue"}]}]));
}

#[test]
fn a_conversation_not_yet_written_has_an_empty_log() {
    let claude = std::env::temp_dir().join(format!("harness-log-{}", std::process::id()));
    std::fs::create_dir_all(claude.join("projects/-x")).unwrap();
    let id = "794235d1-a93c-4c81-a603-a59a6a9703b4";
    // A worker started with `--session-id` before Claude Code writes its first line.
    assert!(transcript_log(&claude, id, id, None).unwrap().is_empty());
    // An agent of a session that cannot be found is still an error.
    assert!(transcript_log(&claude, id, "other", None).is_err());
    std::fs::remove_dir_all(&claude).unwrap();
}

#[test]
fn a_worker_running_bash_has_its_description_as_intent() {
    let line = |content: Value| serde_json::json!({"type": "assistant", "message": {"content": content}});
    let lines = [
        line(serde_json::json!([{"type": "tool_use", "name": "Bash", "input": {"command": "git rebase origin/main", "description": "Rebase the branch"}}])),
    ];
    assert_eq!(intent_of(&lines, 80).as_deref(), Some("Rebase the branch"));
    assert_eq!(intent_of(&lines, 6).as_deref(), Some("Rebase…"));
}

#[test]
fn a_call_without_a_description_has_a_phrase_from_its_tool_and_argument() {
    let call = |name: &str, input: Value| {
        let lines = [serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": name, "input": input}]}})];
        intent_of(&lines, 80)
    };
    assert_eq!(call("Read", serde_json::json!({"file_path": "/a/src/diff.tsx"})).as_deref(), Some("Reading diff.tsx"));
    assert_eq!(call("Edit", serde_json::json!({"file_path": "/a/b.rs", "old_string": "x"})).as_deref(), Some("Editing b.rs"));
    assert_eq!(call("Write", serde_json::json!({"file_path": "/a/notes.md"})).as_deref(), Some("Writing notes.md"));
    assert_eq!(call("Grep", serde_json::json!({"pattern": "fn intent_of"})).as_deref(), Some("Searching for fn intent_of"));
    assert_eq!(call("Skill", serde_json::json!({"skill": "deklonk", "args": "src"})).as_deref(), Some("Running /deklonk"));
    assert_eq!(call("Skill", serde_json::json!({})).as_deref(), Some("Running a skill"));
    assert_eq!(call("Agent", serde_json::json!({"prompt": "Do it", "subagent_type": "coder"})).as_deref(), Some("Starting an agent"));
    assert_eq!(call("mcp__harness__list_tasks", serde_json::json!({})).as_deref(), Some("Using list tasks"));
    // A Bash call by its program and subcommand, past a `cd` and `NAME=value` settings, never the whole command.
    let bash = |command: &str| call("Bash", serde_json::json!({"command": command}));
    assert_eq!(bash("cd /x && PATH=\"$HOME/.cargo/bin:$PATH\" cargo test --lib").as_deref(), Some("Running cargo test"));
    assert_eq!(bash("'/Applications/Harness.app/Contents/MacOS/harness' queue add /tmp/x").as_deref(), Some("Running harness queue"));
    assert_eq!(bash("python3 -I /tmp/sim.py a b").as_deref(), Some("Running python3"));
    assert_eq!(bash("").as_deref(), Some("Running a command"));
}

#[test]
fn the_newest_call_gives_the_intent_even_with_no_description() {
    let line = |content: Value| serde_json::json!({"type": "assistant", "message": {"content": content}});
    let lines = [
        line(serde_json::json!([{"type": "tool_use", "name": "Bash", "input": {"command": "git rebase origin/main", "description": "Rebase the branch"}}])),
        line(serde_json::json!([{"type": "tool_use", "name": "Read", "input": {"file_path": "/a/b.rs"}}])),
        // A sub-agent's call is not the worker's.
        serde_json::json!({"type": "assistant", "isSidechain": true, "message": {"content": [{"type": "tool_use", "name": "Bash", "input": {"command": "ls", "description": "List"}}]}}),
    ];
    assert_eq!(intent_of(&lines, 80).as_deref(), Some("Reading b.rs"));
}

/// A transcript at a fresh path under the temporary folder, written from `records`.
fn transcript(name: &str, records: &[Value]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("harness-{name}-{}.jsonl", std::process::id()));
    std::fs::write(&path, records.iter().map(|r| format!("{r}\n")).collect::<String>()).unwrap();
    path
}

#[test]
fn the_intent_is_found_behind_more_than_the_tail_of_other_records() {
    // Claude Code writes request records and attachments between calls; 300 KiB of them push the call out of the tail.
    let call = serde_json::json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "name": "Bash", "input": {"command": "npm test", "description": "Run the tests"}}]}});
    let blob = serde_json::json!({"type": "api-request-blob", "blob": "x".repeat(30 * 1024)});
    let mut records = vec![call];
    records.extend(std::iter::repeat_n(blob, 10));
    let path = transcript("intent-behind-tail", &records);
    let intent = last_intent(&path, 80);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(intent.as_deref(), Some("Run the tests"));
}

#[test]
fn a_transcript_not_written_yet_has_no_intent() {
    assert_eq!(last_intent(&std::env::temp_dir().join("harness-no-such-transcript.jsonl"), 80), None);
}

#[test]
fn a_session_is_found_in_another_folder_than_its_projects_main_one() {
    let claude = std::env::temp_dir().join(format!("harness-session-dir-{}", std::process::id()));
    let id = "794235d1-a93c-4c81-a603-a59a6a9703b4";
    // The session started in /old, which the project no longer lists first.
    std::fs::create_dir_all(claude.join("projects/-old")).unwrap();
    std::fs::write(claude.join(format!("projects/-old/{id}.jsonl")), "").unwrap();
    let (found, missing) = (session_dir(&claude, "/new", id), session_dir(&claude, "/new", "other"));
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(found, claude.join("projects/-old"));
    // With no transcript anywhere yet, the main folder's, where it will be written.
    assert_eq!(missing, claude.join("projects/-new"));
}

/// The log's last entry, for a transcript of `records` and a pane showing `running`.
fn last_entry(name: &str, records: &[Value], running: Option<&str>) -> Value {
    let claude = std::env::temp_dir().join(format!("harness-{name}-{}", std::process::id()));
    std::fs::create_dir_all(claude.join("projects/-x")).unwrap();
    let id = "794235d1-a93c-4c81-a603-a59a6a9703b4";
    let lines: String = records.iter().map(|r| format!("{r}\n")).collect();
    std::fs::write(claude.join(format!("projects/-x/{id}.jsonl")), lines).unwrap();
    let log = transcript_log(&claude, id, id, running).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    serde_json::to_value(log.last()).unwrap()
}

fn bash(uuid: &str, id: &str, command: &str) -> Value {
    serde_json::json!({"type": "assistant", "uuid": uuid, "isSidechain": false,
        "message": {"content": [{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": command}}]}})
}

fn result(uuid: &str, id: &str) -> Value {
    serde_json::json!({"type": "user", "uuid": uuid, "isSidechain": false,
        "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "ok"}]}})
}

#[test]
fn a_call_with_no_result_yet_is_the_logs_last_entry() {
    let got = last_entry("running", &[bash("a", "t1", "ls"), result("b", "t1"), bash("c", "t2", "sleep 60")], None);
    assert_eq!(got, serde_json::json!({"key": "c:0", "time": null, "kind": "tool", "name": "Bash", "arg": "sleep 60"}));
    // The pane's call is the same one: not shown twice.
    let got = last_entry("running-same", &[bash("a", "t1", "ls"), result("b", "t1"), bash("c", "t2", "sleep 60")], Some("sleep 60"));
    assert_eq!(got["key"], "c:0");
}

#[test]
fn a_call_the_pane_shows_before_the_transcript_does_is_added() {
    let got = last_entry("pane", &[bash("a", "t1", "ls"), result("b", "t1")], Some("sleep 60"));
    assert_eq!(got, serde_json::json!({"key": "running:sleep 60", "time": null, "kind": "tool", "name": "Bash", "arg": "sleep 60"}));
    // The pane still shows a call that has just finished, cut short by its width.
    let got = last_entry("pane-done", &[bash("a", "t1", "sleep 60 && make all"), result("b", "t1")], Some("sleep 60 && ma…"));
    assert_eq!(got["key"], "a:0");
}

/// An empty folder for one test, under the system's temp folder.
fn fresh_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-pin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes `records` to `path` as JSON lines, making its folder.
fn write_jsonl(path: &Path, records: &[Value]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, records.iter().map(|r| format!("{r}\n")).collect::<String>()).unwrap();
}

fn set_age(path: &Path, age: Duration) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(std::time::SystemTime::now() - age).unwrap();
}

/// A `claude` folder whose `sessions/` holds four sessions `list` shows and seven it leaves out.
fn sessions_folder(name: &str) -> PathBuf {
    let claude = fresh_dir(name);
    let me = std::process::id();
    let sessions = claude.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let session = |file: &str, v: Value| std::fs::write(sessions.join(file), v.to_string()).unwrap();
    session("live.json", serde_json::json!({"pid": me, "bridgeSessionId": "b1", "name": "live", "cwd": "/w", "sessionId": "S1", "tmux": "proj:@1.%999901"}));
    session("cloud.json", serde_json::json!({"pid": me, "name": "cloud", "cwd": "/c", "sessionId": "S2", "tmux": format!("{}cloud-7:@2.%999902", crate::tmux::PREFIX)}));
    session("plain.json", serde_json::json!({"pid": me, "bridgeSessionId": "b3", "name": "plain", "cwd": "/p", "tmux": "proj:@1"}));
    session("asker.json", serde_json::json!({"pid": me, "bridgeSessionId": "b4", "name": "asker", "cwd": "/a", "sessionId": "S3"}));
    // Only the assistant's own tmux session is left out, not one whose name starts the same.
    session("near.json", serde_json::json!({"pid": me, "bridgeSessionId": "b5", "name": "near", "cwd": "/n", "sessionId": "S4", "tmux": format!("{}-2:@1.%999903", crate::tmux::ASSISTANT)}));
    session("assistant.json", serde_json::json!({"pid": me, "bridgeSessionId": "b6", "name": "assistant", "cwd": "/", "tmux": format!("{}:@1.%999904", crate::tmux::ASSISTANT)}));
    session("dead.json", serde_json::json!({"pid": 99_999_999, "bridgeSessionId": "b7", "name": "dead", "cwd": "/"}));
    session("local.json", serde_json::json!({"pid": me, "name": "local", "cwd": "/", "tmux": "other:@1.%999905"}));
    session("named-cloud.json", serde_json::json!({"pid": me, "name": "named-cloud", "cwd": "/", "tmux": "x-harness-cloud-1:@1.%999906"}));
    session("notes.txt", serde_json::json!({"pid": me, "bridgeSessionId": "b8", "name": "notes", "cwd": "/"}));
    std::fs::write(sessions.join("broken.json"), "{").unwrap();

    let project = claude.join("projects/-w");
    let assistant = |model: &str, stop: &str, content: Value| {
        serde_json::json!({"type": "assistant", "isSidechain": false, "timestamp": "2026-01-02T00:00:00Z",
            "message": {"model": model, "stop_reason": stop, "content": content}})
    };
    let start_helper = assistant("claude-fable-5", "tool_use", serde_json::json!([
        {"type": "tool_use", "id": "a1", "name": "Agent", "input": {"name": "helper", "description": "Write the tests"}}]));
    let ask_to_push = assistant("claude-fable-5", "end_turn", serde_json::json!([{"type": "text", "text": "Done.\nShall I push?"}]));
    write_jsonl(&project.join("S1.jsonl"), &[start_helper, ask_to_push]);

    let pick = assistant("claude-opus-5", "tool_use", serde_json::json!([{"type": "tool_use", "id": "q1", "name": "AskUserQuestion",
        "input": {"questions": [{"question": "Pick one?", "header": "Pick", "options": [{"label": "A"}]}]}}]));
    let mut pick = pick;
    pick["message"]["usage"] = serde_json::json!({"input_tokens": 150_000});
    write_jsonl(&project.join("S3.jsonl"), &[pick]);
    set_age(&project.join("S3.jsonl"), Duration::from_secs(2 * 60 * 60));

    write_jsonl(&project.join("S4.jsonl"), &[assistant("claude-opus-5", "tool_use", serde_json::json!([
        {"type": "tool_use", "id": "r1", "name": "Read", "input": {"file_path": "/n/a.rs"}}]))]);
    claude
}

/// `list`'s sessions by name, as the page receives them, with each one's question.
fn listed(claude: &Path) -> BTreeMap<String, (Value, Option<String>)> {
    list(claude, &claude.join("usage")).into_iter().map(|s| (s.name.clone().unwrap(), (serde_json::to_value(&s).unwrap(), s.question))).collect()
}

#[test]
fn list_shows_running_project_sessions_with_their_state() {
    let claude = sessions_folder("list");
    let got = listed(&claude);
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(got.keys().collect::<Vec<_>>(), ["asker", "cloud", "live", "near", "plain"]);

    let (live, question) = &got["live"];
    assert_eq!(question.as_deref(), Some("Shall I push?"));
    assert_eq!(live, &serde_json::json!({"pid": std::process::id(), "bridgeSessionId": "b1", "name": "live", "cwd": "/w", "sessionId": "S1",
        "tmuxSession": "proj", "tmuxPane": "%999901", "working": false, "asking": true, "asked": null, "blocked": "Waiting for your answer", "fable": true, "cold": null}));

    let (asker, question) = &got["asker"];
    assert_eq!(question.as_deref(), Some("Pick one?"));
    assert_eq!((&asker["working"], &asker["asking"], &asker["fable"], &asker["tmuxSession"], &asker["tmuxPane"]),
        (&serde_json::json!(false), &serde_json::json!(true), &serde_json::json!(false), &Value::Null, &Value::Null));
    assert_eq!(asker["asked"], serde_json::json!({"time": "2026-01-02T00:00:00Z", "screen": false,
        "questions": [{"question": "Pick one?", "header": "Pick", "options": [{"label": "A", "description": ""}], "multiSelect": false}]}));
    assert_eq!(asker["cold"], serde_json::json!({"minutes": 120, "tokens": 150_000}));

    let (near, _) = &got["near"];
    assert_eq!((&near["working"], &near["asking"], &near["tmuxSession"]), (&serde_json::json!(true), &serde_json::json!(false), &serde_json::json!(format!("{}-2", crate::tmux::ASSISTANT))));

    // A cloud session has no Remote Control id, and this one no transcript yet.
    let (cloud, question) = &got["cloud"];
    assert_eq!(question, &None);
    assert_eq!(cloud, &serde_json::json!({"pid": std::process::id(), "bridgeSessionId": null, "name": "cloud", "cwd": "/c", "sessionId": "S2",
        "tmuxSession": format!("{}cloud-7", crate::tmux::PREFIX), "tmuxPane": "%999902", "working": false, "asking": false, "asked": null, "blocked": null, "fable": false, "cold": null}));

    // A tmux name with no pane part gives the session but no pane.
    let (plain, _) = &got["plain"];
    assert_eq!((&plain["tmuxSession"], &plain["tmuxPane"]), (&serde_json::json!("proj"), &Value::Null));
}

#[test]
fn list_without_a_sessions_folder_is_empty() {
    let claude = fresh_dir("list-none");
    let got = list(&claude, &claude.join("usage"));
    std::fs::remove_dir_all(&claude).unwrap();
    assert!(got.is_empty());
}

const LOG_ID: &str = "794235d1-a93c-4c81-a603-a59a6a9703b4";

/// The log of transcript `transcript` of session `LOG_ID`, whose records are `records`, as the page receives it.
fn log_of(name: &str, transcript: &str, records: &[Value], running: Option<&str>) -> Value {
    let claude = fresh_dir(name);
    let project = claude.join("projects/-x");
    write_jsonl(&project.join(format!("{LOG_ID}.jsonl")), &[]);
    write_jsonl(&project.join(format!("{transcript}.jsonl")), records);
    let log = transcript_log(&claude, LOG_ID, transcript, running).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    serde_json::to_value(log).unwrap()
}

fn prompt(uuid: &str, sidechain: bool, text: &str) -> Value {
    serde_json::json!({"type": "user", "uuid": uuid, "isSidechain": sidechain, "timestamp": "2026-01-02T00:00:00Z", "message": {"content": text}})
}

fn said(uuid: &str, sidechain: bool, text: &str) -> Value {
    serde_json::json!({"type": "assistant", "uuid": uuid, "isSidechain": sidechain, "message": {"content": [{"type": "text", "text": text}]}})
}

fn read_call(uuid: &str, id: &str) -> Value {
    serde_json::json!({"type": "assistant", "uuid": uuid, "isSidechain": false,
        "message": {"content": [{"type": "tool_use", "id": id, "name": "Read", "input": {"file_path": "/a.rs"}}]}})
}

#[test]
fn transcript_log_refuses_names_that_leave_the_projects_folder() {
    let claude = fresh_dir("log-names");
    let refused = |id: &str, transcript: &str| transcript_log(&claude, id, transcript, None).err();
    let not_a_name = Some("Not a transcript name.".to_string());
    assert_eq!(refused("../x", "x"), not_a_name);
    assert_eq!(refused("", "x"), not_a_name);
    assert_eq!(refused("x", "a/../b"), not_a_name);
    assert_eq!(refused("x", "a//b"), not_a_name);
    assert_eq!(refused("x", "a.b"), not_a_name);
    std::fs::remove_dir_all(&claude).unwrap();
}

#[test]
fn transcript_log_of_a_missing_transcript_is_an_error() {
    let claude = fresh_dir("log-missing");
    write_jsonl(&claude.join(format!("projects/-x/{LOG_ID}.jsonl")), &[]);
    let got = transcript_log(&claude, LOG_ID, "other", None).err();
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(got.as_deref(), Some("The transcript could not be read."));
}

#[test]
fn transcript_log_shows_the_task_and_a_gap_once_the_tail_has_lost_them() {
    // Over the 256 KiB tail, in records that give no log lines and are small enough to count toward it.
    let filler = |uuid: &str| serde_json::json!({"type": "system", "uuid": uuid, "content": "x".repeat(60 * 1024)});
    let records = [
        prompt("other", true, "Someone else's task"),
        prompt("reminder", false, "<system-reminder>Not a task</system-reminder>"),
        prompt("task", false, "Do the task"),
        filler("f1"),
        filler("f2"),
        filler("f3"),
        filler("f4"),
        filler("f5"),
        prompt("later", false, "And this"),
    ];
    let got = log_of("log-task", LOG_ID, &records, None);
    assert_eq!(got, serde_json::json!([
        {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
        {"key": "gap", "time": null, "kind": "gap"},
        {"key": "later:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": "And this"},
    ]));
}

#[test]
fn transcript_log_shows_a_task_still_in_the_tail_once() {
    let got = log_of("log-task-tail", LOG_ID, &[prompt("task", false, "Do the task"), said("s", false, "On it.")], None);
    assert_eq!(got, serde_json::json!([
        {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": "Do the task"},
        {"key": "s:0", "time": null, "kind": "text", "text": "On it."},
    ]));
}

#[test]
fn an_interrupt_is_its_own_entry_not_a_message() {
    let records = [prompt("p", false, "Do it"), prompt("i", false, "[Request interrupted by user]\n")];
    let got = log_of("log-interrupt", LOG_ID, &records, None);
    assert_eq!(got, serde_json::json!([
        {"key": "p:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": "Do it"},
        {"key": "i:0", "time": "2026-01-02T00:00:00Z", "kind": "interrupted"},
    ]));
}

#[test]
fn a_pane_agents_log_leaves_out_its_sidechain_records() {
    let records = [said("side", true, "Someone else"), said("own", false, "Mine")];
    let got = log_of("log-mate", LOG_ID, &records, None);
    assert_eq!(got, serde_json::json!([{"key": "own:0", "time": null, "kind": "text", "text": "Mine"}]));
}

#[test]
fn only_the_logs_last_call_keeps_its_result() {
    let records = [read_call("a", "t1"), result("b", "t1"), bash("c", "t2", "ls"), result("d", "t2"), said("e", false, "Done.")];
    let got = log_of("log-results", LOG_ID, &records, None);
    assert_eq!(got, serde_json::json!([
        {"key": "a:0", "time": null, "kind": "tool", "name": "Read", "arg": "/a.rs"},
        {"key": "c:0", "time": null, "kind": "tool", "name": "Bash", "arg": "ls", "result": "ok"},
        {"key": "e:0", "time": null, "kind": "text", "text": "Done."},
    ]));
}

#[test]
fn the_pane_command_is_added_after_text_and_after_another_tools_call() {
    let running = |e: &Value| e["key"] == "running:make";
    // The last call is a finished Bash with another command; text after it does not count as a call.
    let got = log_of("log-run-1", LOG_ID, &[bash("a", "t1", "ls"), result("b", "t1"), said("c", false, "Next.")], Some("make"));
    assert!(running(&got[2]));
    assert_eq!(got[0]["result"], Value::Null, "the pane's call is now the last");
    // A finished call to another tool whose argument starts with the command.
    let read_make = serde_json::json!({"type": "assistant", "uuid": "a", "isSidechain": false,
        "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Read", "input": {"file_path": "make"}}]}});
    let got = log_of("log-run-2", LOG_ID, &[read_make, result("b", "t1")], Some("make"));
    assert!(running(&got[1]));
    // No calls at all.
    let got = log_of("log-run-3", LOG_ID, &[said("a", false, "Hello")], Some("make"));
    assert!(running(&got[1]));
}

#[test]
fn the_pane_command_waits_while_another_call_is_open() {
    let got = log_of("log-run-open", LOG_ID, &[read_call("a", "t1")], Some("make"));
    assert_eq!(got.as_array().unwrap().len(), 1);
    assert_eq!(got[0]["key"], "a:0");
}

/// `(title, url, published_at, key)` of each artifact `scan` has found.
fn found(scan: &ArtifactScan) -> Vec<(String, String, Option<String>, String)> {
    scan.found.iter().map(|a| (a.title.clone(), a.url.clone(), a.published_at.clone(), a.key.clone())).collect()
}

fn call(id: Option<&str>, name: &str, input: Value) -> Value {
    let mut b = serde_json::json!({"type": "tool_use", "name": name, "input": input});
    if let Some(id) = id {
        b["id"] = id.into();
    }
    serde_json::json!({"type": "assistant", "message": {"content": [b]}})
}

fn mcp_result(id: &str, time: Option<&str>, content: Value, is_error: bool) -> Value {
    let mut v = serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": content, "is_error": is_error}]}});
    if let Some(time) = time {
        v["timestamp"] = time.into();
    }
    v
}

fn text_block(r: Value) -> Value {
    serde_json::json!([{"type": "text", "text": r.to_string()}])
}

#[test]
fn scan_artifacts_finds_each_publish_from_its_result() {
    let dir = fresh_dir("artifacts");
    let path = dir.join("t.jsonl");
    let report = serde_json::json!({"url": "https://claude.ai/artifact/abc", "title": "Report", "slug": "report"});
    let mut lines: Vec<String> = [
        // A result before any call is pending is not read.
        mcp_result("c1", Some("T0"), text_block(report.clone()), false),
        call(Some("c1"), "mcp__claude-artifacts__publish_files", serde_json::json!({})),
        mcp_result("c1", Some("T1"), text_block(report.clone()), false),
        // The built-in tool publishes when it has no action; its result is on the record.
        call(Some("c2"), "Artifact", serde_json::json!({"file": "x"})),
        serde_json::json!({"type": "user", "timestamp": "T2", "toolUseResult": {"url": "https://claude.ai/artifact/def", "artifact_id": "id-def"},
            "message": {"content": [{"type": "tool_result", "tool_use_id": "c2", "content": "done"}]}}),
        call(Some("c3"), "Artifact", serde_json::json!({"action": "list"})),
        serde_json::json!({"type": "user", "toolUseResult": {"url": "https://claude.ai/artifact/listed"},
            "message": {"content": [{"type": "tool_result", "tool_use_id": "c3", "content": "listed"}]}}),
        call(Some("c4"), "mcp__claude-artifacts__guide", serde_json::json!({})),
        mcp_result("c4", None, text_block(serde_json::json!({"url": "https://claude.ai/artifact/guide"})), false),
        // A failed call is dropped, and a later result for it ignored.
        call(Some("c5"), "mcp__claude-artifacts__publish_version", serde_json::json!({})),
        mcp_result("c5", None, text_block(serde_json::json!({"url": "https://claude.ai/artifact/err"})), true),
        mcp_result("c5", None, text_block(serde_json::json!({"url": "https://claude.ai/artifact/late"})), false),
        call(Some("c6"), "mcp__claude-artifacts__edit_version", serde_json::json!({})),
        mcp_result("c6", None, text_block(serde_json::json!({"url": "https://evil.example/claude.ai/artifact/x"})), false),
        // An MCP result as a plain string; no title, slug or time.
        call(Some("c7"), "mcp__claude-artifacts__create_from_type", serde_json::json!({})),
        mcp_result("c7", None, serde_json::json!({"url": "https://claude.ai/artifact/ghi"}).to_string().into(), false),
        call(None, "mcp__claude-artifacts__publish_files", serde_json::json!({})),
        mcp_result("c99", None, text_block(serde_json::json!({"url": "https://claude.ai/artifact/unknown"})), false),
    ]
    .iter()
    .map(|v| format!("{v}\n"))
    .collect();
    lines.insert(3, "{\"name\":\"Artifact\" not json\n".into());
    let mut bytes: Vec<u8> = lines.concat().into_bytes();
    bytes.extend(b"\xff\xfe claude.ai/artifact/ \"name\":\"Artifact\"\n");
    std::fs::write(&path, &bytes).unwrap();
    let mut scan = ArtifactScan::default();
    scan_artifacts(&path, &mut scan);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(found(&scan), [
        ("Report".into(), "https://claude.ai/artifact/abc".into(), Some("T1".into()), "report".into()),
        ("https://claude.ai/artifact/def".into(), "https://claude.ai/artifact/def".into(), Some("T2".into()), "id-def".into()),
        ("https://claude.ai/artifact/ghi".into(), "https://claude.ai/artifact/ghi".into(), None, "https://claude.ai/artifact/ghi".into()),
    ]);
    assert_eq!(scan.offset, bytes.len() as u64);
    assert!(scan.pending.is_empty());
}

#[test]
fn scan_artifacts_leaves_a_line_still_being_written_for_the_next_poll() {
    let dir = fresh_dir("artifacts-partial");
    let path = dir.join("t.jsonl");
    let publish = format!("{}\n", call(Some("c1"), "mcp__claude-artifacts__publish_files", serde_json::json!({})));
    let done = format!("{}\n", mcp_result("c1", Some("T1"), text_block(serde_json::json!({"url": "https://claude.ai/artifact/abc"})), false));
    let (head, tail) = done.split_at(done.len() / 2);
    std::fs::write(&path, format!("{publish}{head}")).unwrap();
    let mut scan = ArtifactScan::default();
    scan_artifacts(&path, &mut scan);
    assert_eq!((scan.offset, scan.found.len()), (publish.len() as u64, 0));
    std::fs::write(&path, format!("{publish}{done}")).unwrap();
    scan_artifacts(&path, &mut scan);
    assert_eq!((scan.offset, found(&scan)[0].1.as_str()), ((publish.len() + done.len()) as u64, "https://claude.ai/artifact/abc"));
    // Read again with nothing new: nothing is added.
    scan_artifacts(&path, &mut scan);
    assert_eq!(scan.found.len(), 1);
    // A shorter file is a new transcript: read from its start, dropping what was found.
    std::fs::write(&path, tail).unwrap();
    scan_artifacts(&path, &mut scan);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((scan.offset, scan.found.len(), scan.pending.len()), (tail.len() as u64, 0, 0));
}

#[test]
fn scan_artifacts_of_a_missing_file_changes_nothing() {
    let mut scan = ArtifactScan { offset: 7, ..Default::default() };
    scan.pending.insert("c1".into(), "Artifact".into());
    scan_artifacts(&std::env::temp_dir().join("harness-pin-no-such-transcript.jsonl"), &mut scan);
    assert_eq!((scan.offset, scan.pending.len()), (7, 1));
}

#[test]
fn usage_counts_tokens_once_tools_by_program_and_time_mid_turn() {
    let lines = [
        serde_json::json!({"type": "user", "timestamp": "2026-12-06T10:00:00.000Z", "message": {"content": "go"}}),
        serde_json::json!({"type": "assistant", "timestamp": "2026-12-06T10:00:10.000Z", "requestId": "r", "message": {"id": "a", "model": "m1", "usage": {"input_tokens": 3, "output_tokens": 5, "cache_read_input_tokens": 7, "cache_creation_input_tokens": 11}, "content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "A=1 cargo  test"}}]}}),
        serde_json::json!({"type": "assistant", "timestamp": "2026-12-06T10:00:20.000Z", "requestId": "r", "message": {"id": "a", "model": "m1", "usage": {"input_tokens": 3, "output_tokens": 5, "cache_read_input_tokens": 7, "cache_creation_input_tokens": 11}, "content": [{"type": "tool_use", "id": "t2", "name": "Read", "input": {}}]}}),
        serde_json::json!({"type": "user", "timestamp": "2026-12-06T10:00:21.000Z", "message": {"content": [{"type": "tool_result", "tool_use_id": "t2"}]}}),
        serde_json::json!({"type": "assistant", "timestamp": "2026-12-06T10:00:30.000Z", "requestId": "s", "message": {"id": "b", "model": "m2", "usage": {"output_tokens": 1}, "content": [{"type": "text", "text": "ok"}]}}),
        serde_json::json!({"type": "user", "timestamp": "2026-12-06T11:00:00.000Z", "message": {"content": "again"}}),
        serde_json::json!({"type": "assistant", "timestamp": "2026-12-06T11:00:05.500Z", "message": {"id": "c", "model": "<synthetic>", "content": []}}),
    ];
    let mut u = Usage::default();
    add_usage(&mut u, lines.into_iter(), true, &mut HashSet::new());
    assert_eq!((u.model.as_deref(), u.tokens, u.agent_secs), (Some("m2"), [3, 6, 7, 11], 30.0));
    assert_eq!(u.tools.into_iter().collect::<Vec<_>>(), [(("Bash".into(), "cargo".into()), 1), (("Read".into(), String::new()), 1)]);
    assert_eq!(unix_secs("1970-01-02T00:01:01.5Z"), Some(86_461.5));
}

#[test]
fn blocked_reason_puts_a_question_then_a_failure_then_a_missing_report() {
    assert_eq!(blocked_reason(false, None, false, false), None);
    assert_eq!(blocked_reason(false, None, false, true).as_deref(), Some("Stopped without a report"));
    assert_eq!(blocked_reason(true, Some("server_error"), false, true).as_deref(), Some("Waiting for your answer"));
    assert_eq!(blocked_reason(false, Some("server_error"), false, true).as_deref(), Some("Stopped by an error (server error)"));
    assert_eq!(blocked_reason(false, Some("rate_limit"), false, true).as_deref(), Some("Stopped at its usage limit"));
}
