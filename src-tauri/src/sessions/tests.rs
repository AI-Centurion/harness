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
    let (_, asking, asked, ..) = turn(&dir, "s");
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
    let (_, asking, asked, ..) = turn(&dir, "s");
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
    assert!(transcript_log(&claude, id, id, Cursor::Open).unwrap().entries.is_empty());
    // An agent of a session that cannot be found is still an error.
    assert!(transcript_log(&claude, id, "other", Cursor::Open).is_err());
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

fn result(uuid: &str, id: &str) -> Value {
    serde_json::json!({"type": "user", "uuid": uuid, "isSidechain": false,
        "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "ok"}]}})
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
        "tmuxSession": "proj", "tmuxPane": "%999901", "working": false, "asking": true, "asked": null, "blocked": "Waiting for your answer", "fable": true, "cold": null, "previews": []}));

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
        "tmuxSession": format!("{}cloud-7", crate::tmux::PREFIX), "tmuxPane": "%999902", "working": false, "asking": false, "asked": null, "blocked": null, "fable": false, "cold": null, "previews": []}));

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

/// The entries of the opened log of transcript `transcript` of session `LOG_ID`, whose records are `records`, as the
/// page receives them.
fn log_of(name: &str, transcript: &str, records: &[Value]) -> Value {
    let claude = fresh_dir(name);
    let project = claude.join("projects/-x");
    write_jsonl(&project.join(format!("{LOG_ID}.jsonl")), &[]);
    write_jsonl(&project.join(format!("{transcript}.jsonl")), records);
    let log = transcript_log(&claude, LOG_ID, transcript, Cursor::Open).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    serde_json::to_value(log.entries).unwrap()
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
    let refused = |id: &str, transcript: &str| transcript_log(&claude, id, transcript, Cursor::Open).err();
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
    let got = transcript_log(&claude, LOG_ID, "other", Cursor::Open).err();
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(got.as_deref(), Some("The transcript could not be read."));
}

#[test]
fn transcript_log_with_both_names_fine_reads_an_empty_transcript_as_empty() {
    let got = log_of("log-empty", LOG_ID, &[]);
    assert_eq!(got, serde_json::json!([]));
}

/// A transcript of `rounds` rounds after a task: the agent's text, then a Read call and its result. Its messages are
/// the task and each round's text.
fn rounds(rounds: usize) -> Vec<Value> {
    let mut records = vec![prompt("task", false, "Do the task")];
    for i in 1..=rounds {
        records.extend([said(&format!("s{i}"), false, &format!("Step {i}")), read_call(&format!("c{i}"), &format!("t{i}")), result(&format!("r{i}"), &format!("t{i}"))]);
    }
    records
}

/// A `claude` folder for one test whose session `LOG_ID` has the transcript `records`, and that transcript's path.
fn log_folder(name: &str, records: &[Value]) -> (PathBuf, PathBuf) {
    let claude = fresh_dir(name);
    let path = claude.join(format!("projects/-x/{LOG_ID}.jsonl"));
    write_jsonl(&path, records);
    (claude, path)
}

/// The log of `LOG_ID` in `claude` read at `cursor`: its entries' keys, start and end.
fn page(claude: &Path, cursor: Cursor) -> (Vec<String>, u64, u64) {
    let page = transcript_log(claude, LOG_ID, LOG_ID, cursor).unwrap();
    (page.entries.iter().map(|e| e.key.clone()).collect(), page.start, page.end)
}

/// The byte offset where line `n` (from 0) of `records`, written by `write_jsonl`, starts.
fn line_start(records: &[Value], n: usize) -> u64 {
    records[..n].iter().map(|r| r.to_string().len() as u64 + 1).sum()
}

fn appended(path: &Path, text: &str) {
    use std::io::Write;
    std::fs::OpenOptions::new().append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
}

#[test]
fn an_opened_log_holds_the_last_30_messages_and_the_calls_between_them() {
    let records = rounds(40);
    let (claude, path) = log_folder("log-open", &records);
    let (keys, start, end) = page(&claude, Cursor::Open);
    std::fs::remove_dir_all(&claude).unwrap();
    // Rounds 11 to 40: thirty texts, each with the call after it; the page starts at round 11's text.
    let want: Vec<String> = (11..=40).flat_map(|i| [format!("s{i}:0"), format!("c{i}:0")]).collect();
    assert_eq!(keys, want);
    assert_eq!(start, line_start(&records, 1 + 10 * 3));
    assert_eq!(end, std::fs::metadata(&path).map_or(line_start(&records, records.len()), |m| m.len()));
}

#[test]
fn an_earlier_page_reaches_back_to_the_start_with_the_task_first() {
    let records = rounds(40);
    let (claude, _) = log_folder("log-before", &records);
    let (_, start, _) = page(&claude, Cursor::Open);
    let got = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::Before(start)).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!((got.start, got.end), (0, start));
    let keys: Vec<&str> = got.entries.iter().map(|e| e.key.as_str()).collect();
    let want: Vec<String> = std::iter::once("task:0".to_string()).chain((1..=10).flat_map(|i| [format!("s{i}:0"), format!("c{i}:0")])).collect();
    assert_eq!(keys, want);
    assert_eq!(serde_json::to_value(&got.entries[0]).unwrap()["kind"], "task");
}

#[test]
fn a_page_stops_at_its_oldest_message_when_another_message_comes_before() {
    // 31 messages: the page holds the last 30 and starts at the first of them, not at the start of the file.
    let records = rounds(30);
    let (claude, _) = log_folder("log-31", &records);
    let (keys, start, _) = page(&claude, Cursor::Open);
    assert_eq!((keys[0].as_str(), start), ("s1:0", line_start(&records, 1)));
    // An earlier page of only the task reaches the start; its first message is the task.
    let got = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::Before(start)).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(serde_json::to_value(&got.entries).unwrap(), serde_json::json!([
        {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
    ]));
}

#[test]
fn a_page_of_30_messages_with_records_before_them_reaches_the_start() {
    // Claude Code writes records that are not messages before the task; with no message before them the page takes them in.
    let mut records = vec![serde_json::json!({"type": "summary", "uuid": "head"})];
    records.extend(rounds(29));
    let (claude, _) = log_folder("log-head", &records);
    let (keys, start, _) = page(&claude, Cursor::Open);
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!((keys[0].as_str(), start), ("task:0", 0));
}

#[test]
fn a_refresh_reads_only_whole_lines_written_since() {
    let records = rounds(1);
    let (claude, path) = log_folder("log-after", &records);
    let (_, _, end) = page(&claude, Cursor::Open);
    assert_eq!(page(&claude, Cursor::After(end)), (vec![], end, end));
    let next = said("s2", false, "Step 2").to_string();
    let partial = said("s3", false, "Step 3").to_string();
    appended(&path, &format!("{next}\n{}", &partial[..10]));
    let got = page(&claude, Cursor::After(end));
    let end2 = end + next.len() as u64 + 1;
    assert_eq!(got, (vec!["s2:0".to_string()], end, end2));
    // The rest of the line still being written comes with the next refresh.
    appended(&path, &format!("{}\n", &partial[10..]));
    let got = page(&claude, Cursor::After(end2));
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(got.0, ["s3:0"]);
}

#[test]
fn an_opened_log_leaves_out_a_line_still_being_written() {
    let records = rounds(1);
    let (claude, path) = log_folder("log-open-partial", &records);
    appended(&path, "{\"type\": \"assis");
    let (keys, start, end) = page(&claude, Cursor::Open);
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(keys, ["task:0", "s1:0", "c1:0"]);
    assert_eq!((start, end), (0, line_start(&records, records.len())));
}

#[test]
fn a_refresh_past_the_end_of_a_transcript_written_again_opens_it() {
    let records = rounds(1);
    let (claude, _) = log_folder("log-rewritten", &records);
    let got = page(&claude, Cursor::After(1_000_000));
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(got, (vec!["task:0".to_string(), "s1:0".into(), "c1:0".into()], 0, line_start(&records, records.len())));
}

#[test]
fn a_late_tool_result_comes_back_as_its_calls_entry() {
    let edit = serde_json::json!({"type": "assistant", "uuid": "e", "isSidechain": false, "message": {"content": [
        {"type": "tool_use", "id": "t9", "name": "Edit", "input": {"file_path": "/a.rs", "old_string": "x", "new_string": "y"}}]}});
    let (claude, path) = log_folder("log-late", &[prompt("task", false, "Do the task"), edit]);
    let open = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::Open).unwrap();
    let patch = serde_json::json!([{"oldStart": 3, "lines": [" a", "-x", "+y"]}]);
    let done = serde_json::json!({"type": "user", "uuid": "d", "isSidechain": false, "toolUseResult": {"structuredPatch": patch},
        "message": {"content": [{"type": "tool_result", "tool_use_id": "t9", "content": "Edited"}]}});
    appended(&path, &format!("{done}\n"));
    let got = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::After(open.end)).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(open.entries[1].key, "e:0");
    assert_eq!(serde_json::to_value(&got.entries).unwrap(), serde_json::json!([
        {"key": "e:0", "time": null, "kind": "tool", "name": "Edit", "arg": "/a.rs", "diff": patch, "result": "Edited"},
    ]));
}

#[test]
fn an_earlier_page_ending_on_a_call_finds_its_result_in_the_page_after() {
    // A message typed while the call ran is written before its result, so the newer page starts between them.
    let mut records = vec![prompt("task", false, "Do the task"), read_call("c0", "t0"), prompt("typed", false, "Also this")];
    records.push(result("r0", "t0"));
    records.extend((1..=29).map(|i| said(&format!("s{i}"), false, "Step")));
    let (claude, _) = log_folder("log-split", &records);
    let (keys, start, _) = page(&claude, Cursor::Open);
    assert_eq!((keys[0].as_str(), start), ("typed:0", line_start(&records, 2)));
    let got = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::Before(start)).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    let got = serde_json::to_value(&got.entries).unwrap();
    assert_eq!(got[1], serde_json::json!({"key": "c0:0", "time": null, "kind": "tool", "name": "Read", "arg": "/a.rs", "result": "ok"}));
}

#[test]
fn a_refresh_whose_result_has_no_call_found_gives_nothing_for_it() {
    let (claude, path) = log_folder("log-orphan", &[prompt("task", false, "Do the task")]);
    let (_, _, end) = page(&claude, Cursor::Open);
    appended(&path, &format!("{}\n", result("r", "nowhere")));
    let got = page(&claude, Cursor::After(end));
    std::fs::remove_dir_all(&claude).unwrap();
    assert!(got.0.is_empty());
}

/// Claude Code's records of a compaction: its boundary, then the summary the agent goes on from.
fn compaction(boundary: &str, summary: &str) -> [Value; 2] {
    [
        serde_json::json!({"type": "system", "subtype": "compact_boundary", "uuid": boundary, "isSidechain": false,
            "timestamp": "2026-01-02T00:00:00Z", "content": "Conversation compacted"}),
        serde_json::json!({"type": "user", "uuid": summary, "isSidechain": false, "isCompactSummary": true,
            "isVisibleInTranscriptOnly": true, "message": {"content":
            format!("This session is being continued from a previous conversation. {}", "s".repeat(14 * 1024))}}),
    ]
}

#[test]
fn a_compaction_is_one_marker_and_keeps_the_turns_before_it() {
    // After a compaction Claude Code writes listings of its tools and skills, about 30 KiB each, that the log never shows.
    let listing = |uuid: &str| serde_json::json!({"type": "attachment", "uuid": uuid, "attachment": {"type": "skill_listing", "content": "x".repeat(30 * 1024)}});
    let mut records = vec![prompt("task", false, "Do the task"), said("s1", false, "On it."), prompt("q", false, "And this?"), said("s2", false, "Done.")];
    records.extend(compaction("boundary", "summary"));
    records.extend((0..9).map(|i| listing(&format!("l{i}"))));
    records.push(prompt("after", false, "Next"));
    let got = log_of("log-compacted", LOG_ID, &records);
    assert_eq!(got, serde_json::json!([
        {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
        {"key": "s1:0", "time": null, "kind": "text", "text": "On it."},
        {"key": "q:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": "And this?"},
        {"key": "s2:0", "time": null, "kind": "text", "text": "Done."},
        {"key": "boundary", "time": "2026-01-02T00:00:00Z", "kind": "compacted"},
        {"key": "after:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": "Next"},
    ]));
}

#[test]
fn a_compactions_summary_is_not_shown_as_a_message() {
    let mut records = vec![prompt("task", false, "Do the task")];
    records.extend(compaction("boundary", "summary"));
    let got = log_of("log-summary", LOG_ID, &records);
    assert_eq!(got, serde_json::json!([
        {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
        {"key": "boundary", "time": "2026-01-02T00:00:00Z", "kind": "compacted"},
    ]));
}

#[test]
fn the_first_message_of_a_log_read_from_its_start_is_the_task() {
    let got = log_of("log-task-tail", LOG_ID, &[prompt("task", false, "Do the task"), said("s", false, "On it.")]);
    assert_eq!(got, serde_json::json!([
        {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
        {"key": "s:0", "time": null, "kind": "text", "text": "On it."},
    ]));
}

#[test]
fn a_message_harness_wrote_is_marked_auto_without_its_horse() {
    let records = [prompt("a", false, "🐴 Do the task\n"), prompt("b", false, "Typed 🐴 here")];
    let got = log_of("log-auto", LOG_ID, &records);
    assert_eq!(got, serde_json::json!([
        {"key": "a:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task", "auto": true},
        {"key": "b:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": "Typed 🐴 here"},
    ]));
}

#[test]
fn an_interrupt_is_its_own_entry_not_a_message() {
    let records = [prompt("p", false, "Do it"), prompt("i", false, "[Request interrupted by user]\n")];
    let got = log_of("log-interrupt", LOG_ID, &records);
    assert_eq!(got, serde_json::json!([
        {"key": "p:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do it"},
        {"key": "i:0", "time": "2026-01-02T00:00:00Z", "kind": "interrupted"},
    ]));
}

#[test]
fn a_pane_agents_log_leaves_out_its_sidechain_records() {
    let records = [said("side", true, "Someone else"), said("own", false, "Mine")];
    let got = log_of("log-mate", LOG_ID, &records);
    assert_eq!(got, serde_json::json!([{"key": "own:0", "time": null, "kind": "text", "text": "Mine"}]));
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
    scan_new_lines(&path, &mut scan);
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
    scan_new_lines(&path, &mut scan);
    assert_eq!((scan.offset, scan.found.len()), (publish.len() as u64, 0));
    std::fs::write(&path, format!("{publish}{done}")).unwrap();
    scan_new_lines(&path, &mut scan);
    assert_eq!((scan.offset, found(&scan)[0].1.as_str()), ((publish.len() + done.len()) as u64, "https://claude.ai/artifact/abc"));
    // Read again with nothing new: nothing is added.
    scan_new_lines(&path, &mut scan);
    assert_eq!(scan.found.len(), 1);
    // A shorter file is a new transcript: read from its start, dropping what was found.
    std::fs::write(&path, tail).unwrap();
    scan_new_lines(&path, &mut scan);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((scan.offset, scan.found.len(), scan.pending.len()), (tail.len() as u64, 0, 0));
}

#[test]
fn scan_artifacts_of_a_missing_file_changes_nothing() {
    let mut scan = ArtifactScan { offset: 7, ..Default::default() };
    scan.pending.insert("c1".into(), "Artifact".into());
    scan_new_lines(&std::env::temp_dir().join("harness-pin-no-such-transcript.jsonl"), &mut scan);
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

#[test]
fn call_phrase_names_each_tool_and_its_argument() {
    let phrase = |name: &str, input: Value| call_phrase(name, &input);
    assert_eq!(phrase("Bash", serde_json::json!({"command": "ls -la"})), "Running ls");
    assert_eq!(phrase("Bash", serde_json::json!({})), "Running a command");
    assert_eq!(phrase("Read", serde_json::json!({"file_path": "  /a/src/diff.tsx  "})), "Reading diff.tsx");
    assert_eq!(phrase("Read", serde_json::json!({"file_path": "/"})), "Reading a file");
    assert_eq!(phrase("Read", serde_json::json!({})), "Reading a file");
    assert_eq!(phrase("Edit", serde_json::json!({"file_path": "/a/b.rs"})), "Editing b.rs");
    assert_eq!(phrase("Edit", serde_json::json!({})), "Editing a file");
    assert_eq!(phrase("MultiEdit", serde_json::json!({"file_path": "/a/c.rs"})), "Editing c.rs");
    assert_eq!(phrase("MultiEdit", serde_json::json!({})), "Editing a file");
    assert_eq!(phrase("NotebookEdit", serde_json::json!({"notebook_path": "/n/x.ipynb", "file_path": "/n/y.rs"})), "Editing x.ipynb");
    assert_eq!(phrase("NotebookEdit", serde_json::json!({"file_path": "/n/y.rs"})), "Editing a notebook");
    assert_eq!(phrase("Write", serde_json::json!({"file_path": "/a/notes.md"})), "Writing notes.md");
    assert_eq!(phrase("Write", serde_json::json!({})), "Writing a file");
    assert_eq!(phrase("Grep", serde_json::json!({"pattern": "  fn main "})), "Searching for fn main");
    assert_eq!(phrase("Grep", serde_json::json!({"pattern": "   "})), "Searching the code");
    assert_eq!(phrase("Glob", serde_json::json!({"pattern": "**/*.rs"})), "Finding **/*.rs");
    assert_eq!(phrase("Glob", serde_json::json!({})), "Finding files");
    assert_eq!(phrase("Skill", serde_json::json!({"skill": "/deklonk"})), "Running /deklonk");
    assert_eq!(phrase("Skill", serde_json::json!({"skill": "clean-code"})), "Running /clean-code");
    assert_eq!(phrase("Skill", serde_json::json!({"skill": " / "})), "Running a skill");
    assert_eq!(phrase("Agent", serde_json::json!({"prompt": "x"})), "Starting an agent");
    assert_eq!(phrase("Task", serde_json::json!({})), "Starting an agent");
    assert_eq!(phrase("WebSearch", serde_json::json!({"query": "rust llvm-cov"})), "Searching the web for rust llvm-cov");
    assert_eq!(phrase("WebSearch", serde_json::json!({})), "Searching the web");
    assert_eq!(phrase("WebFetch", serde_json::json!({"url": "https://docs.rs/serde/latest"})), "Reading docs.rs");
    assert_eq!(phrase("WebFetch", serde_json::json!({"url": "docs.rs"})), "Reading a web page");
    assert_eq!(phrase("WebFetch", serde_json::json!({})), "Reading a web page");
    assert_eq!(phrase("AskUserQuestion", serde_json::json!({"questions": []})), "Asking a question");
    assert_eq!(phrase("TodoWrite", serde_json::json!({})), "Updating its to-do list");
    assert_eq!(phrase("mcp__claude-artifacts__publish_files", serde_json::json!({})), "Using publish files");
    assert_eq!(phrase("Some_Tool", serde_json::json!({})), "Using Some Tool");
    assert_eq!(phrase("", serde_json::json!({})), "Using ");
}

#[test]
fn read_back_of_a_missing_file_is_none() {
    assert!(read_back(&std::env::temp_dir().join("harness-pin-no-such-back.jsonl"), |_| true).is_none());
}

#[test]
fn read_back_widens_the_window_until_the_lines_hold_what_is_looked_for() {
    let dir = fresh_dir("read-back-found");
    let path = dir.join("t.jsonl");
    // 40 records of 20 KiB: 800 KiB, so the first window of 256 KiB holds only the newest dozen.
    let records: Vec<Value> = (0..40).map(|n| serde_json::json!({"n": n, "pad": "x".repeat(20 * 1024)})).collect();
    write_jsonl(&path, &records);
    let ns = |lines: Vec<Value>| lines.iter().map(|v| v["n"].as_u64().unwrap()).collect::<Vec<_>>();
    let calls = std::cell::Cell::new(0);
    let tail = read_back(&path, |_| {
        calls.set(calls.get() + 1);
        true
    })
    .unwrap();
    assert_eq!(calls.get(), 1);
    // The first line of a window is cut off and left out.
    assert_eq!(ns(tail), (28..40).collect::<Vec<_>>());
    let sought = read_back(&path, |lines| lines.iter().any(|v| v["n"] == 5)).unwrap();
    assert_eq!(ns(sought), (0..40).collect::<Vec<_>>());
    let middle = read_back(&path, |lines| lines.iter().any(|v| v["n"] == 20)).unwrap();
    assert_eq!(ns(middle), (15..40).collect::<Vec<_>>());
    // Never found: the whole file, with the predicate not asked once the window starts at the beginning.
    let never = std::cell::Cell::new(0);
    let all = read_back(&path, |_| {
        never.set(never.get() + 1);
        false
    })
    .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(ns(all).len(), 40);
    assert_eq!(never.get(), 2);
}

#[test]
fn read_back_counts_a_line_of_exactly_64_kib_as_big() {
    let dir = fresh_dir("read-back-big");
    let path = dir.join("t.jsonl");
    // 100 KiB of small records, one record serialised to exactly 64 KiB, then 150 KiB of small records.
    let small = |n: usize| serde_json::json!({"n": n, "pad": "y".repeat(4 * 1024)});
    let mut big = serde_json::json!({"n": 100, "pad": ""});
    let pad = 64 * 1024 - big.to_string().len();
    big["pad"] = "x".repeat(pad).into();
    assert_eq!(big.to_string().len(), 64 * 1024);
    let mut records: Vec<Value> = (0..25).map(small).collect();
    records.push(big);
    records.extend((25..62).map(small));
    write_jsonl(&path, &records);
    // The first window (256 KiB) holds the big line whole, but it does not count, so the window doubles to the start.
    let got = read_back(&path, |_| true).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got.len(), 63);
}

#[test]
fn read_back_counts_only_the_conversations_turns() {
    let dir = fresh_dir("read-back-turns");
    let path = dir.join("t.jsonl");
    // 200 KiB of turns, then 300 KiB of records the log never shows: they do not count, so the window reaches the start.
    let turn = |n: usize, kind: &str| serde_json::json!({"type": kind, "n": n, "pad": "t".repeat(20 * 1024)});
    let other = |n: usize, kind: &str| serde_json::json!({"type": kind, "n": n, "pad": "o".repeat(20 * 1024)});
    let mut records: Vec<Value> = (0..10).map(|n| turn(n, if n % 2 == 0 { "user" } else { "assistant" })).collect();
    records.extend((10..25).map(|n| other(n, ["attachment", "api-request-blob", "system"][n % 3])));
    let mut summary = turn(25, "user");
    summary["isCompactSummary"] = true.into();
    records.push(summary);
    write_jsonl(&path, &records);
    let got = read_back(&path, |_| true).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got.len(), 26);
}

#[test]
fn read_back_stops_at_16_mib() {
    let dir = fresh_dir("read-back-max");
    let path = dir.join("t.jsonl");
    // 17 MiB of 1 KiB records, so the window stops growing before it reaches the start.
    let line = |n: usize| {
        let head = format!("{{\"n\":{n},\"pad\":\"");
        format!("{head}{}\"}}\n", "x".repeat(1024 - head.len() - 3))
    };
    assert_eq!((line(0).len(), line(17_000).len()), (1024, 1024));
    let text: String = (0..17 * 1024).map(line).collect();
    std::fs::write(&path, text).unwrap();
    let got = read_back(&path, |_| false).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got.len(), 16 * 1024);
    assert_eq!(got[0]["n"], 1024);
}

/// What `add_usage` makes of `lines`, starting from nothing.
fn usage_of(lines: Vec<Value>, main: bool) -> Usage {
    let mut u = Usage::default();
    add_usage(&mut u, lines.into_iter(), main, &mut HashSet::new());
    u
}

fn answer(time: Option<&str>, id: &str, model: &str, usage: Option<Value>, content: Value) -> Value {
    let mut v = serde_json::json!({"type": "assistant", "requestId": "r", "message": {"id": id, "model": model, "content": content}});
    if let Some(time) = time {
        v["timestamp"] = time.into();
    }
    if let Some(usage) = usage {
        v["message"]["usage"] = usage;
    }
    v
}

fn ask(time: &str, content: Value) -> Value {
    serde_json::json!({"type": "user", "timestamp": time, "message": {"content": content}})
}

#[test]
fn add_usage_counts_a_tool_call_once_across_records() {
    let bash = |id: &str, command: Value| serde_json::json!([{"type": "tool_use", "id": id, "name": "Bash", "input": {"command": command}}]);
    let lines = vec![
        answer(None, "a", "m", None, bash("t1", "make".into())),
        // The same call in a record of another answer: not counted again.
        answer(None, "b", "m", None, bash("t1", "make".into())),
        answer(None, "c", "m", None, bash("t2", "A=1 B=2".into())),
        answer(None, "d", "m", None, bash("t3", Value::Null)),
        answer(None, "e", "m", None, serde_json::json!([{"type": "tool_use", "id": "t4", "input": {}}, {"type": "text", "id": "t5", "name": "Read"}])),
    ];
    let u = usage_of(lines, true);
    assert_eq!(u.tools.into_iter().collect::<Vec<_>>(), [
        ((String::new(), String::new()), 1),
        (("Bash".into(), String::new()), 2),
        (("Bash".into(), "make".into()), 1),
    ]);
    assert_eq!(u.tokens, [0; 4]);
}

#[test]
fn add_usage_counts_each_answers_tokens_once() {
    let usage = |n: u64| serde_json::json!({"input_tokens": n, "output_tokens": 10 * n, "cache_read_input_tokens": 100 * n, "cache_creation_input_tokens": 1000 * n});
    let mut no_request = answer(None, "c", "m", Some(usage(3)), serde_json::json!([]));
    no_request.as_object_mut().unwrap().remove("requestId");
    let mut no_id = answer(None, "", "m", Some(usage(4)), serde_json::json!([]));
    no_id["message"].as_object_mut().unwrap().remove("id");
    let lines = vec![
        answer(None, "a", "m", Some(usage(1)), serde_json::json!([])),
        answer(None, "a", "m", Some(usage(1)), serde_json::json!([])),
        // The same message id from another request is another answer.
        {
            let mut v = answer(None, "a", "m", Some(usage(2)), serde_json::json!([]));
            v["requestId"] = "s".into();
            v
        },
        no_request.clone(),
        no_request,
        no_id,
        answer(None, "e", "m", Some(serde_json::json!("not an object")), serde_json::json!([])),
        answer(None, "f", "m", Some(serde_json::json!({"output_tokens": 5})), serde_json::json!([])),
        // A synthetic notice is not an answer.
        answer(None, "g", "<synthetic>", Some(usage(100)), serde_json::json!([])),
        serde_json::json!({"type": "user", "requestId": "r", "message": {"id": "h", "usage": usage(100)}}),
    ];
    let u = usage_of(lines, true);
    assert_eq!(u.tokens, [10, 105, 1000, 10_000]);
}

#[test]
fn add_usage_takes_the_newest_model_of_the_main_transcript_only() {
    let model = |lines: Vec<Value>, main: bool| usage_of(lines, main).model;
    let said = |m: &str| answer(None, "a", m, None, serde_json::json!([]));
    assert_eq!(model(vec![said("m1"), said("m2")], true).as_deref(), Some("m2"));
    // A record with no model keeps the one before.
    let mut none = said("x");
    none["message"].as_object_mut().unwrap().remove("model");
    assert_eq!(model(vec![said("m1"), none], true).as_deref(), Some("m1"));
    let mut side = said("m3");
    side["isSidechain"] = true.into();
    assert_eq!(model(vec![said("m1"), side.clone()], true).as_deref(), Some("m1"));
    let mut not_side = said("m4");
    not_side["isSidechain"] = false.into();
    assert_eq!(model(vec![said("m1"), not_side], true).as_deref(), Some("m4"));
    assert_eq!(model(vec![said("m1"), said("<synthetic>")], true).as_deref(), Some("m1"));
    assert_eq!(model(vec![said("m1")], false), None);
}

#[test]
fn add_usage_times_each_turn_from_its_prompt_to_its_last_answer() {
    let t = |s: &str| format!("2026-12-06T10:00:{s}Z");
    let said = |at: &str| answer(Some(&t(at)), "a", "m", None, serde_json::json!([]));
    let secs = |lines: Vec<Value>, main: bool| usage_of(lines, main).agent_secs;
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("05"), said("07.5")], true), 7.5);
    // Two turns; an answer without a time keeps the turn's last time.
    let untimed = answer(None, "a", "m", None, serde_json::json!([]));
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("04"), untimed, ask(&t("10"), "more".into()), said("13")], true), 7.0);
    // A prompt with no answer after it, and an answer before any prompt, add nothing.
    assert_eq!(secs(vec![said("01"), ask(&t("02"), "go".into())], true), 0.0);
    // An answer timed before its prompt adds nothing.
    assert_eq!(secs(vec![ask(&t("10"), "go".into()), said("04")], true), 0.0);
    // A prompt with a text block counts; tool results, meta and sidechain records, and slash commands do not.
    let blocks = serde_json::json!([{"type": "image"}, {"type": "text", "text": "look"}]);
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("02"), ask(&t("10"), blocks), said("13")], true), 5.0);
    let tool_result = serde_json::json!([{"type": "tool_result", "content": "x"}]);
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("02"), ask(&t("10"), tool_result), said("13")], true), 13.0);
    let mut meta = ask(&t("10"), "meta".into());
    meta["isMeta"] = true.into();
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("02"), meta, said("13")], true), 13.0);
    let mut not_meta = ask(&t("10"), "real".into());
    not_meta["isMeta"] = false.into();
    not_meta["isSidechain"] = false.into();
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("02"), not_meta, said("13")], true), 5.0);
    let mut side = ask(&t("10"), "side".into());
    side["isSidechain"] = true.into();
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("02"), side, said("13")], true), 13.0);
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("02"), ask(&t("10"), "<command-name>".into()), said("13")], true), 13.0);
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("02"), ask(&t("10"), 7.into()), said("13")], true), 13.0);
    // A synthetic notice does not end a turn.
    let notice = answer(Some(&t("30")), "n", "<synthetic>", None, serde_json::json!([]));
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("02"), notice], true), 2.0);
    // A subagent's transcript adds no time of its own.
    assert_eq!(secs(vec![ask(&t("00"), "go".into()), said("05")], false), 0.0);
}

#[test]
fn log_lines_shows_prompts_and_queued_messages() {
    let lines = |v: Value| serde_json::to_value(log_lines(&v, &HashMap::new())).unwrap();
    let typed = serde_json::json!({"type": "user", "uuid": "u", "timestamp": "T", "message": {"content": [
        {"type": "text", "text": " First "}, {"type": "image"}, {"type": "text"}, {"type": "text", "text": "<system-reminder>x"}, {"type": "text", "text": "Second"}]}});
    assert_eq!(lines(typed), serde_json::json!([
        {"key": "u:0", "time": "T", "kind": "message", "text": "First"},
        {"key": "u:1", "time": "T", "kind": "message", "text": "Second"},
    ]));
    let queued = serde_json::json!({"type": "attachment", "uuid": "q", "attachment": {"type": "queued_command", "prompt": "Also this"}, "message": {"content": "not this"}});
    assert_eq!(lines(queued), serde_json::json!([{"key": "q:0", "time": null, "kind": "message", "text": "Also this"}]));
    let queued_blocks = serde_json::json!({"type": "attachment", "uuid": "q", "attachment": {"type": "queued_command", "prompt": [{"type": "text", "text": "Block"}]}});
    assert_eq!(lines(queued_blocks), serde_json::json!([{"key": "q:0", "time": null, "kind": "message", "text": "Block"}]));
    let other = serde_json::json!({"type": "attachment", "uuid": "o", "attachment": {"type": "file", "prompt": "x"}, "message": {"content": [{"type": "text", "text": "x"}]}});
    assert_eq!(lines(other), serde_json::json!([]));
    let no_uuid = serde_json::json!({"type": "user", "message": {"content": "Hi"}});
    assert_eq!(lines(no_uuid), serde_json::json!([{"key": ":0", "time": null, "kind": "message", "text": "Hi"}]));
    let system = serde_json::json!({"type": "system", "uuid": "s", "message": {"content": [{"type": "text", "text": "x"}]}});
    assert_eq!(lines(system), serde_json::json!([]));
}

#[test]
fn log_lines_shows_an_answers_text_and_skips_other_blocks() {
    let v = serde_json::json!({"type": "assistant", "uuid": "a", "timestamp": "T", "message": {"content": [
        {"type": "thinking", "thinking": "hm"}, {"type": "text", "text": "  Done.\n"}, {"type": "text"}, {"text": "untyped"},
        {"type": "tool_use", "id": "t1", "input": {"command": "ls"}}]}});
    assert_eq!(serde_json::to_value(log_lines(&v, &HashMap::new())).unwrap(), serde_json::json!([
        {"key": "a:1", "time": "T", "kind": "text", "text": "Done."},
    ]));
}

#[test]
fn log_lines_shows_a_calls_first_argument_line_cut_and_relative_to_its_folder() {
    let call = |cwd: Option<&str>, input: Value| {
        let mut v = serde_json::json!({"type": "assistant", "uuid": "a", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "X", "input": input}]}});
        if let Some(cwd) = cwd {
            v["cwd"] = cwd.into();
        }
        serde_json::to_value(log_lines(&v, &HashMap::new())).unwrap()[0]["arg"].clone()
    };
    // The keys in order of preference.
    let keys = ["file_path", "command", "pattern", "to", "description", "prompt", "query", "url", "path", "skill"];
    for (i, k) in keys.iter().enumerate() {
        let mut input = serde_json::Map::new();
        for later in &keys[i..] {
            input.insert(later.to_string(), format!("by {later}").into());
        }
        assert_eq!(call(None, input.into()), format!("by {k}"));
    }
    assert_eq!(call(None, serde_json::json!({"file_path": 3, "command": "ls"})), "ls");
    assert_eq!(call(None, serde_json::json!({"other": "x"})), "");
    assert_eq!(call(None, serde_json::json!({"command": "\n  \n  make all  \nmake test"})), "make all");
    assert_eq!(call(None, serde_json::json!({"command": "\n \n"})), "");
    assert_eq!(call(Some("/w"), serde_json::json!({"file_path": "/w/src/a.rs"})), "src/a.rs");
    assert_eq!(call(Some("/w"), serde_json::json!({"file_path": "/wx/a.rs"})), "/wx/a.rs");
    assert_eq!(call(Some("/w"), serde_json::json!({"file_path": "/other/a.rs"})), "/other/a.rs");
    assert_eq!(call(Some(""), serde_json::json!({"file_path": "/a.rs"})), "/a.rs");
    assert_eq!(call(None, serde_json::json!({"file_path": "a.rs"})), "a.rs");
    let long = "é".repeat(201);
    assert_eq!(call(None, serde_json::json!({"command": long})), format!("{}…", "é".repeat(200)));
    let exact = "é".repeat(200);
    assert_eq!(call(None, serde_json::json!({"command": exact.clone()})), exact);
}

#[test]
fn log_lines_shows_a_calls_change_and_result() {
    let edit = serde_json::json!({"type": "assistant", "uuid": "a", "message": {"content": [
        {"type": "tool_use", "id": "e1", "name": "Edit", "input": {"file_path": "a.rs", "old_string": "x", "new_string": "y"}}]}});
    let patch = serde_json::json!([{"oldStart": 3, "lines": [" a", "-x", "+y"]}]);
    let done = serde_json::json!({"type": "user", "toolUseResult": {"structuredPatch": patch}, "message": {"content": [{"type": "tool_result", "tool_use_id": "e1", "content": "Edited"}]}});
    let lines = |results: &HashMap<&str, &Value>| serde_json::to_value(log_lines(&edit, results)).unwrap();
    assert_eq!(lines(&HashMap::new()), serde_json::json!([{"key": "a:0", "time": null, "kind": "tool", "name": "Edit", "arg": "a.rs",
        "diff": [{"lines": ["-x", "+y"]}]}]));
    assert_eq!(lines(&HashMap::from([("e1", &done)])), serde_json::json!([{"key": "a:0", "time": null, "kind": "tool", "name": "Edit", "arg": "a.rs",
        "diff": patch, "result": "Edited"}]));
    // A call that changes nothing keeps its key when its result lands.
    let read = serde_json::json!({"type": "assistant", "uuid": "r", "message": {"content": [{"type": "tool_use", "id": "r1", "name": "Read", "input": {"file_path": "a.rs"}}]}});
    let read_done = serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "r1", "content": [{"type": "text", "text": "fn a"}]}]}});
    assert_eq!(serde_json::to_value(log_lines(&read, &HashMap::from([("r1", &read_done)]))).unwrap(),
        serde_json::json!([{"key": "r:0", "time": null, "kind": "tool", "name": "Read", "arg": "a.rs", "result": "fn a"}]));
}

#[test]
fn log_lines_answers_a_question_with_what_the_model_was_told_when_unanswered() {
    let call = serde_json::json!({"type": "assistant", "uuid": "a", "message": {"content": [{"type": "tool_use", "id": "q1", "name": "AskUserQuestion", "input": {"questions": [
        {"question": "One?", "header": "H1"}, {"question": "Two?"}, {"header": "H3"}]}}]}});
    let declined = serde_json::json!({"type": "user", "toolUseResult": {"answers": {"One?": "Yes", "Two?": 3}},
        "message": {"content": [{"type": "tool_result", "tool_use_id": "q1", "content": "The user declined."}]}});
    let got = serde_json::to_value(log_lines(&call, &HashMap::from([("q1", &declined)]))).unwrap();
    assert_eq!(got, serde_json::json!([{"key": "a:0", "time": null, "kind": "answered", "questions": [
        {"header": "H1", "question": "One?", "answer": "Yes"},
        {"header": "", "question": "Two?", "answer": "The user declined."},
        {"header": "H3", "question": "", "answer": "The user declined."},
    ]}]));
    let no_input = serde_json::json!({"type": "assistant", "uuid": "a", "message": {"content": [{"type": "tool_use", "id": "q1", "name": "AskUserQuestion"}]}});
    assert_eq!(serde_json::to_value(log_lines(&no_input, &HashMap::from([("q1", &declined)]))).unwrap(),
        serde_json::json!([{"key": "a:0", "time": null, "kind": "answered", "questions": []}]));
    let no_id = serde_json::json!({"type": "assistant", "uuid": "a", "message": {"content": [{"type": "tool_use", "name": "AskUserQuestion"}]}});
    let blank_id = serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "x"}]}});
    assert_eq!(serde_json::to_value(log_lines(&no_id, &HashMap::from([("", &blank_id)]))).unwrap()[0]["kind"], "answered");
}

type Transcript = (Option<String>, bool, bool, Option<String>, Option<Asked>, Option<Cold>, Option<u64>, Vec<String>);

/// `read_transcript` of a transcript of `records` last written `age` ago.
fn transcript_state(name: &str, records: &[Value], age: Duration) -> Transcript {
    let dir = fresh_dir(name);
    let path = dir.join("s.jsonl");
    write_jsonl(&path, records);
    set_age(&path, age);
    let got = read_transcript(&dir, "s").unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    got
}

fn reply(model: &str, stop: Value, content: Value) -> Value {
    serde_json::json!({"type": "assistant", "timestamp": "T", "message": {"model": model, "stop_reason": stop, "content": content}})
}

fn text(t: &str) -> Value {
    serde_json::json!([{"type": "text", "text": t}])
}

const NOW: Duration = Duration::ZERO;

#[test]
fn read_transcript_of_a_missing_transcript_is_none() {
    let dir = fresh_dir("transcript-missing");
    let got = read_transcript(&dir, "s");
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(got.is_none());
}

#[test]
fn read_transcript_takes_the_newest_real_model() {
    let model = |records: &[Value]| transcript_state("transcript-model", records, NOW).0;
    let end = |m: &str| reply(m, "end_turn".into(), text("ok"));
    assert_eq!(model(&[end("m1"), end("m2")]).as_deref(), Some("m2"));
    assert_eq!(model(&[end("m1"), end("<synthetic>")]).as_deref(), Some("m1"));
    let user = serde_json::json!({"type": "user", "message": {"model": "u", "content": "hi"}});
    assert_eq!(model(&[end("m1"), user]).as_deref(), Some("m1"));
    let no_model = serde_json::json!({"type": "assistant", "message": {"content": []}});
    assert_eq!(model(&[end("m1"), no_model]).as_deref(), Some("m1"));
    assert_eq!(model(&[]), None);
}

#[test]
fn read_transcript_is_working_until_the_last_turn_ends() {
    let working = |records: &[Value], age: Duration| transcript_state("transcript-working", records, age).1;
    assert!(working(&[reply("m", "tool_use".into(), text("x"))], NOW));
    assert!(working(&[reply("m", Value::Null, text("x"))], NOW));
    assert!(!working(&[reply("m", "end_turn".into(), text("x"))], NOW));
    assert!(!working(&[reply("m", "max_tokens".into(), text("x"))], NOW));
    // A transcript not written for 15 minutes is idle, mid-turn or not.
    assert!(!working(&[reply("m", "tool_use".into(), text("x"))], Duration::from_secs(16 * 60)));
    assert!(working(&[reply("m", "tool_use".into(), text("x"))], Duration::from_secs(14 * 60)));
    // A prompt waits on the answer, unless it is the interrupt notice.
    let prompt = |content: Value| serde_json::json!({"type": "user", "message": {"content": content}});
    assert!(working(&[prompt("Go".into())], NOW));
    assert!(working(&[prompt(serde_json::json!([{"type": "tool_result", "content": "[Request interrupted"}]))], NOW));
    assert!(!working(&[prompt("[Request interrupted by user]".into())], NOW));
    assert!(!working(&[prompt(serde_json::json!([{"type": "image"}, {"type": "text", "text": "[Request interrupted by user for tool use]"}]))], NOW));
    assert!(working(&[prompt(serde_json::json!([{"type": "text", "text": "Go [Request interrupted"}]))], NOW));
    // Records that are not turns are passed over.
    let end = reply("m", "end_turn".into(), text("x"));
    let mut side = prompt("Go".into());
    side["isSidechain"] = true.into();
    assert!(!working(&[end.clone(), side], NOW));
    let mut not_side = prompt("Go".into());
    not_side["isSidechain"] = false.into();
    assert!(working(&[end.clone(), not_side], NOW));
    assert!(!working(&[end.clone(), prompt("<command-name>/clear</command-name>".into())], NOW));
    assert!(!working(&[end.clone(), serde_json::json!({"type": "system", "message": {"content": "x"}})], NOW));
    assert!(!working(&[end, serde_json::json!({"type": "attachment"})], NOW));
    assert!(!working(&[], NOW));
}

#[test]
fn in_turn_is_true_mid_turn_and_without_a_transcript_and_false_once_the_turn_ends() {
    let dir = fresh_dir("in-turn");
    assert!(in_turn(&dir, "s"));
    write_jsonl(&dir.join("s.jsonl"), &[reply("m", "tool_use".into(), text("x"))]);
    assert!(in_turn(&dir, "s"));
    write_jsonl(&dir.join("s.jsonl"), &[reply("m", "end_turn".into(), text("x"))]);
    assert!(!in_turn(&dir, "s"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn read_transcript_is_asking_on_a_question_call_or_an_idle_question() {
    let state = |records: &[Value]| {
        let (_, working, asking, question, ..) = transcript_state("transcript-asking", records, NOW);
        (working, asking, question)
    };
    let end = |content: Value| reply("m", "end_turn".into(), content);
    assert_eq!(state(&[end(text("Done.\n\nShall I push?\n\n"))]), (false, true, Some("Shall I push?".into())));
    assert_eq!(state(&[end(text("Push it **now?**_)\"'”’ \n"))]), (false, true, Some("Push it **now?**_)\"'”’ ".into())));
    assert_eq!(state(&[end(text("Done."))]), (false, false, None));
    assert_eq!(state(&[end(text("Why? Because.\n"))]), (false, false, None));
    // The last text block counts, whatever comes after it.
    let blocks = serde_json::json!([{"type": "text", "text": "Ready?"}, {"type": "text"}, {"type": "text", "text": "Pushed."}, {"type": "tool_use", "name": "Read"}]);
    assert_eq!(state(&[end(blocks)]), (false, false, None));
    let blocks = serde_json::json!([{"type": "text", "text": "Pushed."}, {"type": "text", "text": "Next?"}, {"type": "thinking", "text": "Hm."}]);
    assert_eq!(state(&[end(blocks)]), (false, true, Some("Next?".into())));
    // A question while working is not asking yet.
    assert_eq!(state(&[reply("m", "tool_use".into(), text("Shall I?"))]), (true, false, None));
    // A prompt ending in a question is the user's.
    assert_eq!(state(&[serde_json::json!({"type": "user", "message": {"content": [{"type": "text", "text": "Why?"}]}})]), (true, false, None));
    let ask_call = serde_json::json!([{"type": "text", "text": "Thinking about it."}, {"type": "tool_use", "name": "AskUserQuestion", "input": {"questions": [{"question": "Pick?"}]}}]);
    assert_eq!(state(&[reply("m", "tool_use".into(), ask_call)]), (true, true, Some("Pick?".into())));
    // A question call with no questions gives the last line of its text.
    let ask_empty = serde_json::json!([{"type": "text", "text": "Over to you.\nYour call.\n  \n"}, {"type": "tool_use", "name": "AskUserQuestion", "input": {}}]);
    assert_eq!(state(&[reply("m", "tool_use".into(), ask_empty)]), (true, true, Some("Your call.".into())));
    let ask_bare = serde_json::json!([{"type": "tool_use", "name": "AskUserQuestion"}]);
    assert_eq!(state(&[reply("m", "tool_use".into(), ask_bare)]), (true, true, None));
    let ask_blank = serde_json::json!([{"type": "text", "text": "\n \n"}, {"type": "tool_use", "name": "AskUserQuestion"}]);
    assert_eq!(state(&[reply("m", "tool_use".into(), ask_blank)]), (true, true, None));
    let other_call = serde_json::json!([{"type": "text", "name": "AskUserQuestion", "text": "x"}, {"type": "tool_use", "name": "Read"}]);
    assert_eq!(state(&[reply("m", "tool_use".into(), other_call)]), (true, false, None));
    // A Bash call that waits for a secret, and calls that only look like one.
    let bash = |command: &str| reply("m", "tool_use".into(), serde_json::json!([{"type": "tool_use", "name": "Bash", "input": {"command": command}}]));
    assert_eq!(state(&[bash("harness secret request KEY why")]), (true, true, None));
    assert_eq!(state(&[bash("harness secret done /tmp/x")]), (true, false, None));
    assert_eq!(state(&[bash("tool secret request KEY")]), (true, false, None));
    assert_eq!(state(&[bash("harness secret request")]), (true, false, None));
    let not_bash = reply("m", "tool_use".into(), serde_json::json!([{"type": "tool_use", "name": "Run", "input": {"command": "harness secret request K"}}]));
    assert_eq!(state(&[not_bash]), (true, false, None));
    let not_call = reply("m", "tool_use".into(), serde_json::json!([{"type": "text", "name": "Bash", "input": {"command": "harness secret request K"}}]));
    assert_eq!(state(&[not_call]), (true, false, None));
}

#[test]
fn read_transcript_gives_an_unanswered_question_call_with_its_time() {
    let asked = |records: &[Value]| transcript_state("transcript-asked", records, NOW).4;
    let call = |questions: Value| reply("m", "tool_use".into(), serde_json::json!([{"type": "tool_use", "name": "AskUserQuestion", "input": {"questions": questions}}]));
    let got = asked(&[call(serde_json::json!([{"question": "Pick?"}]))]).unwrap();
    assert_eq!((got.time.as_str(), got.questions.len(), got.screen), ("T", 1, false));
    assert_eq!(asked(&[call(serde_json::json!([]))]), None);
    assert_eq!(asked(&[call(serde_json::json!("not a list"))]), None);
    assert_eq!(asked(&[reply("m", "end_turn".into(), text("Ready?"))]), None);
}

#[test]
fn read_transcript_counts_the_context_the_next_message_resends() {
    let state = |records: &[Value], age: Duration| {
        let (.., cold, tokens, _) = transcript_state("transcript-context", records, age);
        (cold.map(|c| (c.minutes, c.tokens)), tokens)
    };
    let used = |model: &str, usage: Value| {
        let mut v = reply(model, "end_turn".into(), text("ok"));
        v["message"]["usage"] = usage;
        v
    };
    let big = serde_json::json!({"input_tokens": 1, "output_tokens": 1000, "cache_read_input_tokens": 100_000, "cache_creation_input_tokens": 10});
    assert_eq!(state(&[used("m", big.clone())], NOW), (None, Some(100_011)));
    let hours = |h: u64| Duration::from_secs(h * 60 * 60);
    assert_eq!(state(&[used("m", big.clone())], hours(2)), (Some((120, 100_011)), Some(100_011)));
    assert_eq!(state(&[used("m", big.clone())], hours(1) + Duration::from_secs(5)), (Some((60, 100_011)), Some(100_011)));
    assert_eq!(state(&[used("m", big.clone())], hours(1) - Duration::from_secs(60)), (None, Some(100_011)));
    // Exactly the threshold is not cold.
    assert_eq!(state(&[used("m", serde_json::json!({"input_tokens": 100_000}))], hours(2)), (None, Some(100_000)));
    assert_eq!(state(&[used("m", serde_json::json!({"input_tokens": 100_001}))], hours(2)), (Some((120, 100_001)), Some(100_001)));
    // The newest record with usage counts; synthetic notices, sidechains, prompts and records without usage do not.
    let mut side = used("m", serde_json::json!({"input_tokens": 9}));
    side["isSidechain"] = true.into();
    let mut prompt = used("m", serde_json::json!({"input_tokens": 8}));
    prompt["type"] = "user".into();
    let records = [used("m", serde_json::json!({"input_tokens": 5})), used("<synthetic>", serde_json::json!({"input_tokens": 7})), side, prompt,
        used("m", serde_json::json!("none")), reply("m", "end_turn".into(), text("ok"))];
    assert_eq!(state(&records, NOW), (None, Some(5)));
    // A compaction newer than the last request: its summary is what is sent.
    let compact = serde_json::json!({"type": "system", "subtype": "compact_boundary", "compactMetadata": {"postTokens": 200_000}});
    assert_eq!(state(&[used("m", big.clone()), compact.clone()], hours(2)), (Some((120, 200_000)), Some(200_000)));
    let bare = serde_json::json!({"type": "system", "subtype": "compact_boundary"});
    assert_eq!(state(&[used("m", big.clone()), bare], NOW), (None, Some(0)));
    let mut side_compact = compact;
    side_compact["isSidechain"] = true.into();
    assert_eq!(state(&[used("m", big), side_compact], NOW), (None, Some(100_011)));
    assert_eq!(state(&[reply("m", "end_turn".into(), text("ok"))], hours(2)), (None, None));
}

/// The UTC time of unix time `secs`, as Claude Code writes it, by Howard Hinnant's `civil_from_days`.
fn iso(secs: i64) -> String {
    let (days, rest) = (secs.div_euclid(86_400) + 719_468, secs.rem_euclid(86_400));
    let era = days.div_euclid(146_097);
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z", rest / 3600, rest / 60 % 60, rest % 60)
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

/// A Bash call's result that started background task `id` at `time`; `timed_out` when the command ran past its
/// timeout and was moved to the background, with what it had printed so far.
fn task_started(id: &str, time: &str, timed_out: bool) -> Value {
    let stdout = if timed_out { "mutants: 120 of 400 tested" } else { "" };
    serde_json::json!({"type": "user", "timestamp": time, "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "Command running in background"}]},
        "toolUseResult": {"stdout": stdout, "stderr": "", "interrupted": false, "backgroundTaskId": id, "backgroundOutputPath": format!("/tmp/tasks/{id}.output")}})
}

fn notification(id: &str) -> String {
    format!("<task-notification>\n<task-id>{id}</task-id>\n<status>completed</status>\n</task-notification>")
}

/// The user record Claude Code writes when background task `id` ends while the session is idle.
fn task_ended(id: &str) -> Value {
    serde_json::json!({"type": "user", "timestamp": "2026-01-01T00:30:00.000Z", "origin": {"kind": "task-notification"}, "message": {"role": "user", "content": notification(id)}})
}

/// The background tasks `records` start, declare and end.
fn tasks_of(records: &[Value]) -> BackgroundTasks {
    let mut tasks = BackgroundTasks::default();
    records.iter().for_each(|v| tasks.note_record(v));
    tasks
}

/// Whether `records` leave a background task the session waits on open at `now`.
fn open_at(records: &[Value], now: &str) -> bool {
    tasks_of(records).any_working(unix_secs(now).unwrap())
}

/// The addresses of the previews `records` leave open at `now`.
fn previews_at(records: &[Value], now: &str) -> Vec<String> {
    tasks_of(records).previews(unix_secs(now).unwrap())
}

/// An answer whose Bash calls run each of `commands`.
fn runs(commands: &[&str]) -> Value {
    let calls: Vec<Value> = commands.iter().enumerate().map(|(i, c)| serde_json::json!({"type": "tool_use", "id": format!("p{i}"), "name": "Bash", "input": {"command": c}})).collect();
    serde_json::json!({"type": "assistant", "timestamp": "T", "message": {"model": "m", "stop_reason": "tool_use", "content": calls}})
}

/// An answer declaring background task `id` a preview at `url`.
fn declare(id: &str, url: &str) -> Value {
    runs(&[&format!("harness preview {id} {url}")])
}

const STARTED: &str = "2026-01-01T00:00:00.000Z";

#[test]
fn a_background_task_with_no_notification_is_open() {
    assert!(open_at(&[task_started("b1", STARTED, false)], "2026-01-01T00:10:00.000Z"));
    assert!(!open_at(&[], STARTED));
}

#[test]
fn a_background_task_moved_there_on_timeout_is_open() {
    assert!(open_at(&[task_started("b1", STARTED, true)], "2026-01-01T00:10:00.000Z"));
}

#[test]
fn a_background_task_ends_with_its_notification() {
    let now = "2026-01-01T01:00:00.000Z";
    assert!(!open_at(&[task_started("b1", STARTED, false), task_ended("b1")], now));
    // Another task's notification leaves it open.
    assert!(open_at(&[task_started("b1", STARTED, false), task_ended("b2")], now));
    // Mid-turn, the notification is a queued command, its prompt a string or text blocks.
    let queued = |prompt: Value| serde_json::json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": prompt}});
    assert!(!open_at(&[task_started("b1", STARTED, false), queued(notification("b1").into())], now));
    assert!(!open_at(&[task_started("b1", STARTED, false), queued(text(&notification("b1")))], now));
    // A TaskStop call's result ends it too.
    let stopped = serde_json::json!({"type": "user", "toolUseResult": {"message": "Successfully stopped task: b1", "task_id": "b1", "task_type": "local_bash"}});
    assert!(!open_at(&[task_started("b1", STARTED, false), stopped], now));
    // A notification's text in another kind of record, such as an answer quoting it, does not.
    let quoted = serde_json::json!({"type": "assistant", "message": {"content": text(&notification("b1"))}});
    assert!(open_at(&[task_started("b1", STARTED, false), quoted], now));
}

#[test]
fn a_background_task_stops_counting_two_hours_after_it_started() {
    let started = [task_started("b1", STARTED, false)];
    assert!(open_at(&started, "2026-01-01T01:59:59.000Z"));
    assert!(!open_at(&started, "2026-01-01T02:00:00.000Z"));
    assert!(!open_at(&started, "2026-01-01T05:00:00.000Z"));
    // A start with no time cannot be timed, so it never counts.
    let mut untimed = task_started("b1", STARTED, false);
    untimed.as_object_mut().unwrap().remove("timestamp");
    assert!(!open_at(&[untimed], STARTED));
}

#[test]
fn a_session_waiting_on_its_background_task_is_working_however_quiet() {
    let dir = fresh_dir("background-task");
    let path = dir.join("s.jsonl");
    let start = iso(unix_now() - 30 * 60);
    assert_eq!(unix_secs(&start), Some((unix_now() - 30 * 60) as f64));
    // The turn ended with a question, and nothing was written for an hour.
    let records = [task_started("b1", &start, true), reply("m", "end_turn".into(), text("Shall I go on?"))];
    write_jsonl(&path, &records);
    set_age(&path, Duration::from_secs(60 * 60));
    let (_, working, asking, ..) = read_transcript(&dir, "s").unwrap();
    assert!(working);
    assert!(!asking, "a session at work is not asking");
    // Its notification arrives: the session is idle, and its question is waiting.
    write_jsonl(&path, &[&records[..], &[task_ended("b1"), reply("m", "end_turn".into(), text("Shall I go on?"))]].concat());
    set_age(&path, Duration::from_secs(60 * 60));
    let (_, working, asking, ..) = read_transcript(&dir, "s").unwrap();
    assert!(!working);
    assert!(asking);
    // A rewritten, shorter transcript is read again from its start.
    write_jsonl(&path, &records[..1]);
    set_age(&path, Duration::from_secs(60 * 60));
    assert!(read_transcript(&dir, "s").unwrap().1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_plain_log_has_who_said_what_and_leaves_out_markers_and_untimed_entries() {
    let at = |n: u8| Some(format!("2026-12-14T10:0{n}:00Z"));
    let entry = |time: Option<String>, kind| Entry { key: String::new(), time, kind };
    let answered = Answered { header: "H".into(), question: "Which?".into(), answer: "This".into() };
    let log = [
        entry(at(0), Kind::Task { text: "fix it".into(), auto: false }),
        entry(at(1), Kind::Message { text: "and test it".into(), auto: false }),
        entry(at(1), Kind::Task { text: "work here".into(), auto: true }),
        entry(at(1), Kind::Message { text: "checks failed".into(), auto: true }),
        entry(at(2), Kind::Text { text: "Done.".into() }),
        entry(at(3), Kind::Tool { name: "Bash".into(), arg: "ls".into(), diff: None, result: None }),
        entry(at(4), Kind::Answered { questions: vec![answered] }),
        entry(at(6), Kind::Interrupted),
        entry(at(7), Kind::Compacted),
        entry(None, Kind::Text { text: "raw".into() }),
    ];
    let texts: Vec<String> = plain_log(&log).into_iter().map(|(_, t)| t).collect();
    assert_eq!(texts, ["User: fix it", "User: and test it", "Harness: work here", "Harness: checks failed", "Claude: Done.", "Tool: Bash ls", "Asked: Which?\nAnswer: This"]);
    assert_eq!(plain_log(&log)[6].0, "2026-12-14T10:04:00Z");
}

const LATER: &str = "2026-01-01T00:10:00.000Z";

#[test]
fn a_declared_preview_is_not_work_and_shows_its_address() {
    let records = [task_started("b1", STARTED, false), declare("b1", "http://127.0.0.1:8767")];
    assert!(!open_at(&records, LATER));
    assert_eq!(previews_at(&records, LATER), ["http://127.0.0.1:8767"]);
    // Another task still open is still work.
    let both = [&records[..], &[task_started("b2", STARTED, false)]].concat();
    assert!(open_at(&both, LATER));
    assert_eq!(previews_at(&both, LATER), ["http://127.0.0.1:8767"]);
    // An undeclared task is work, with no preview.
    assert!(open_at(&[task_started("b1", STARTED, false)], LATER));
    assert!(previews_at(&[task_started("b1", STARTED, false)], LATER).is_empty());
}

#[test]
fn a_preview_declared_before_its_start_is_read_counts_once_the_task_starts() {
    let records = [declare("b1", "http://localhost:5173/"), task_started("b1", STARTED, false)];
    assert!(!open_at(&records, LATER));
    assert_eq!(previews_at(&records, LATER), ["http://localhost:5173/"]);
    // Declared and never started: nothing shows.
    assert!(previews_at(&records[..1], LATER).is_empty());
    // Declared, then ended before its start was read: the start that follows is work again.
    let ended = [declare("b1", "http://localhost:5173/"), task_ended("b1"), task_started("b1", STARTED, false)];
    assert!(open_at(&ended, LATER));
    assert!(previews_at(&ended, LATER).is_empty());
}

#[test]
fn a_preview_goes_when_its_task_ends_or_two_hours_pass() {
    let records = [task_started("b1", STARTED, false), declare("b1", "http://127.0.0.1:8767")];
    assert!(previews_at(&[&records[..], &[task_ended("b1")]].concat(), LATER).is_empty());
    let stopped = serde_json::json!({"type": "user", "toolUseResult": {"message": "Successfully stopped task: b1", "task_id": "b1", "task_type": "local_bash"}});
    assert!(previews_at(&[&records[..], &[stopped]].concat(), LATER).is_empty());
    assert_eq!(previews_at(&records, "2026-01-01T01:59:59.000Z").len(), 1);
    assert!(previews_at(&records, "2026-01-01T02:00:00.000Z").is_empty());
    assert!(!open_at(&records, "2026-01-01T02:00:00.000Z"));
}

#[test]
fn previews_are_listed_oldest_first_each_address_once() {
    let records = [
        task_started("b2", "2026-01-01T00:05:00.000Z", false),
        task_started("b1", STARTED, false),
        task_started("b3", "2026-01-01T00:06:00.000Z", false),
        declare("b2", "http://b"),
        declare("b1", "http://a"),
        declare("b3", "http://a"),
    ];
    assert_eq!(previews_at(&records, LATER), ["http://a", "http://b"]);
    // A second declaration for a task replaces its address.
    let again = [task_started("b1", STARTED, false), declare("b1", "http://a"), declare("b1", "http://c")];
    assert_eq!(previews_at(&again, LATER), ["http://c"]);
}

#[test]
fn a_preview_declaration_is_read_from_a_bash_call_by_path_or_quoted() {
    let declared = |command: &str| declared_previews(&runs(&[command]));
    let want = vec![("b1".to_string(), "http://127.0.0.1:8767".to_string())];
    assert_eq!(declared("harness preview b1 http://127.0.0.1:8767"), want);
    assert_eq!(declared("'/Applications/Harness.app/Contents/MacOS/harness' preview b1 'http://127.0.0.1:8767'"), want);
    assert_eq!(declared("cd /tmp && harness preview \"b1\" http://127.0.0.1:8767 && echo ok"), want);
    assert_eq!(declared_previews(&runs(&["echo hi", "harness preview b1 http://127.0.0.1:8767"])), want);
    // Not a declaration: another command's preview, too few words, a bad address, or not a Bash call.
    assert!(declared("npm run preview b1 http://x").is_empty());
    assert!(declared("harness preview b1").is_empty());
    assert!(declared("harness preview b1 file:///etc/passwd").is_empty());
    let mut other_tool = runs(&["harness preview b1 http://x"]);
    other_tool["message"]["content"][0]["name"] = "Write".into();
    assert!(declared_previews(&other_tool).is_empty());
    let mut from_user = runs(&["harness preview b1 http://x"]);
    from_user["type"] = "user".into();
    assert!(declared_previews(&from_user).is_empty());
}

#[test]
fn check_preview_takes_a_task_id_and_a_web_address() {
    assert_eq!(check_preview("b1", "http://127.0.0.1:8767"), Ok(()));
    assert_eq!(check_preview("b1", "https://example.com/path?q=1#x"), Ok(()));
    assert_eq!(check_preview("", "http://x"), Err("The task id is empty.".into()));
    for url in ["ftp://x", "localhost:3000", "http://", "https:///path", "http://a b"] {
        assert_eq!(check_preview("b1", url), Err(format!("{url} is not an http or https address.")));
    }
}

#[test]
fn preview_cli_confirms_good_arguments_and_says_how_to_use_it() {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        preview_cli(&args(&["b1", "http://127.0.0.1:8767"])),
        Ok("Harness shows http://127.0.0.1:8767 on this agent's row until background task b1 ends.".into())
    );
    let usage = Err("Usage: harness preview <task-id> <url>".to_string());
    assert_eq!(preview_cli(&args(&[])), usage);
    assert_eq!(preview_cli(&args(&["b1"])), usage);
    assert_eq!(preview_cli(&args(&["b1", "http://x", "more"])), usage);
    assert_eq!(preview_cli(&args(&["b1", "x"])), Err("x is not an http or https address.".into()));
}

#[test]
fn a_session_with_a_preview_running_stops_working_and_asks() {
    let dir = fresh_dir("background-preview");
    let path = dir.join("s.jsonl");
    let start = iso(unix_now() - 30 * 60);
    let question = reply("m", "end_turn".into(), text("Shall I delete the old branch?"));
    let records = [task_started("b1", &start, false), declare("b1", "http://127.0.0.1:8767"), question.clone()];
    write_jsonl(&path, &records);
    set_age(&path, Duration::from_secs(60 * 60));
    let (_, working, asking, .., previews) = read_transcript(&dir, "s").unwrap();
    assert!(!working, "a preview is not work");
    assert!(asking);
    assert_eq!(previews, ["http://127.0.0.1:8767"]);
    assert_eq!(turn(&dir, "s"), (false, true, None, None, vec!["http://127.0.0.1:8767".to_string()]));
    // Its task ends: the preview goes.
    write_jsonl(&path, &[&records[..], &[task_ended("b1"), question]].concat());
    set_age(&path, Duration::from_secs(60 * 60));
    let (_, working, asking, .., previews) = read_transcript(&dir, "s").unwrap();
    assert!(!working);
    assert!(asking);
    assert!(previews.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(turn(&dir, "s"), (false, false, None, None, Vec::new()));
}

#[test]
fn lines_read_back_cross_the_reads_they_are_read_in() {
    let dir = fresh_dir("lines-back");
    let path = dir.join("t.jsonl");
    // Lines longer than a read, so each read ends inside one.
    let long = |c: char| c.to_string().repeat(BACK_CHUNK as usize + 10);
    std::fs::write(&path, format!("{}\n{}\nhalf", long('a'), long('b'))).unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let len = file.metadata().unwrap().len();
    let got: Vec<(u64, Vec<u8>)> = LinesBack::new(&mut file, len).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    let line = BACK_CHUNK + 11;
    assert_eq!(got, [(2 * line, b"half".to_vec()), (line, long('b').into_bytes()), (0, long('a').into_bytes())]);
}

#[test]
fn lines_back_from_past_the_end_of_a_file_are_none() {
    // A transcript cut short after its length was read.
    let dir = fresh_dir("lines-back-past");
    let path = dir.join("t.jsonl");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let got: Vec<(u64, Vec<u8>)> = LinesBack::new(&mut file, 100).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got, []);
}

#[test]
fn lines_from_past_the_end_of_a_file_are_none() {
    let dir = fresh_dir("lines-from");
    let path = dir.join("t.jsonl");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let mut file = std::fs::File::open(&path).unwrap();
    let got: Vec<Vec<u8>> = lines_from(&mut file, 4).collect();
    let past: Vec<Vec<u8>> = lines_from(&mut file, 100).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((got, past), (vec![b"two".to_vec()], vec![]));
}

#[test]
fn finding_records_skips_lines_that_are_not_json_and_records_without_the_id() {
    let lines = ["not json t1".as_bytes().to_vec(), result("r0", "t1x").to_string().into_bytes(), result("r1", "t1").to_string().into_bytes()];
    let got = find_records(lines.into_iter(), HashSet::from(["t1".to_string()]), result_id);
    assert_eq!(got, [result("r1", "t1")]);
}

#[test]
fn the_last_prompt_is_the_users_only_when_they_typed_it() {
    let dir = std::env::temp_dir().join(format!("harness-prompted-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.jsonl");
    let user = |content: serde_json::Value| serde_json::json!({"type": "user", "message": {"content": content}});
    let reply = serde_json::json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Done."}]}});
    let result = user(serde_json::json!([{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]));
    let queued = |prompt: &str| serde_json::json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": prompt}});
    let prompted = |lines: &[serde_json::Value]| {
        std::fs::write(&path, lines.iter().map(|l| l.to_string() + "\n").collect::<String>()).unwrap();
        user_prompted_last(&path)
    };
    let brief = user(serde_json::json!("\u{1f434} Item number: 1"));
    let typed = user(serde_json::json!([{"type": "text", "text": "shut down colima"}]));
    let reminder = user(serde_json::json!("<system-reminder>x</system-reminder>"));
    assert!(!prompted(&[brief.clone(), reply.clone()]), "Harness wrote the brief");
    assert!(prompted(&[brief.clone(), typed.clone(), reply.clone(), result.clone(), reply.clone()]), "a tool result is not a prompt");
    assert!(prompted(&[brief.clone(), typed.clone(), reminder, reply.clone()]), "a system reminder is not a prompt");
    assert!(!prompted(&[typed.clone(), reply.clone(), user(serde_json::json!("\u{1f434} Checks failed.")), reply.clone()]));
    assert!(prompted(&[brief.clone(), reply.clone(), queued("lets leave it installed"), reply.clone()]), "typed while it worked");
    assert!(!prompted(&[result, reply]), "no prompt at all");
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!user_prompted_last(&path), "no transcript");
}
