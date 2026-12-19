use super::*;

mod artifacts;
mod background;
mod files;
mod intent;
mod line_scan;
mod list;
mod log_lines;
mod token_usage;
mod transcript_log;
mod turn_state;

/// A transcript at a fresh path under the temporary folder, written from `records`.
fn transcript(name: &str, records: &[Value]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("harness-{name}-{}.jsonl", std::process::id()));
    std::fs::write(
        &path,
        records.iter().map(|r| format!("{r}\n")).collect::<String>(),
    )
    .unwrap();
    path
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
    std::fs::write(
        path,
        records.iter().map(|r| format!("{r}\n")).collect::<String>(),
    )
    .unwrap();
}

fn set_age(path: &Path, age: Duration) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(std::time::SystemTime::now() - age)
        .unwrap();
}

/// A `claude` folder whose `sessions/` holds four sessions `list` shows and seven it leaves out.
fn sessions_folder(name: &str) -> PathBuf {
    let claude = fresh_dir(name);
    let me = std::process::id();
    let sessions = claude.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let session =
        |file: &str, v: Value| std::fs::write(sessions.join(file), v.to_string()).unwrap();
    session(
        "live.json",
        serde_json::json!({"pid": me, "bridgeSessionId": "b1", "name": "live", "cwd": "/w", "sessionId": "S1", "tmux": "proj:@1.%999901"}),
    );
    session(
        "cloud.json",
        serde_json::json!({"pid": me, "name": "cloud", "cwd": "/c", "sessionId": "S2", "tmux": format!("{}cloud-7:@2.%999902", crate::tmux::PREFIX)}),
    );
    session(
        "plain.json",
        serde_json::json!({"pid": me, "bridgeSessionId": "b3", "name": "plain", "cwd": "/p", "tmux": "proj:@1"}),
    );
    session(
        "asker.json",
        serde_json::json!({"pid": me, "bridgeSessionId": "b4", "name": "asker", "cwd": "/a", "sessionId": "S3"}),
    );
    // Only the assistant's own tmux session is left out, not one whose name starts the same.
    session(
        "near.json",
        serde_json::json!({"pid": me, "bridgeSessionId": "b5", "name": "near", "cwd": "/n", "sessionId": "S4", "tmux": format!("{}-2:@1.%999903", crate::tmux::ASSISTANT)}),
    );
    session(
        "assistant.json",
        serde_json::json!({"pid": me, "bridgeSessionId": "b6", "name": "assistant", "cwd": "/", "tmux": format!("{}:@1.%999904", crate::tmux::ASSISTANT)}),
    );
    session(
        "dead.json",
        serde_json::json!({"pid": 99_999_999, "bridgeSessionId": "b7", "name": "dead", "cwd": "/"}),
    );
    session(
        "local.json",
        serde_json::json!({"pid": me, "name": "local", "cwd": "/", "tmux": "other:@1.%999905"}),
    );
    session(
        "named-cloud.json",
        serde_json::json!({"pid": me, "name": "named-cloud", "cwd": "/", "tmux": "x-harness-cloud-1:@1.%999906"}),
    );
    session(
        "notes.txt",
        serde_json::json!({"pid": me, "bridgeSessionId": "b8", "name": "notes", "cwd": "/"}),
    );
    std::fs::write(sessions.join("broken.json"), "{").unwrap();

    let project = claude.join("projects/-w");
    let assistant = |model: &str, stop: &str, content: Value| {
        serde_json::json!({"type": "assistant", "isSidechain": false, "timestamp": "2026-01-02T00:00:00Z",
            "message": {"model": model, "stop_reason": stop, "content": content}})
    };
    let start_helper = assistant(
        "claude-fable-5",
        "tool_use",
        serde_json::json!([
        {"type": "tool_use", "id": "a1", "name": "Agent", "input": {"name": "helper", "description": "Write the tests"}}]),
    );
    let ask_to_push = assistant(
        "claude-fable-5",
        "end_turn",
        serde_json::json!([{"type": "text", "text": "Done.\nShall I push?"}]),
    );
    write_jsonl(&project.join("S1.jsonl"), &[start_helper, ask_to_push]);

    let pick = assistant(
        "claude-opus-5",
        "tool_use",
        serde_json::json!([{"type": "tool_use", "id": "q1", "name": "AskUserQuestion",
        "input": {"questions": [{"question": "Pick one?", "header": "Pick", "options": [{"label": "A"}]}]}}]),
    );
    let mut pick = pick;
    pick["message"]["usage"] = serde_json::json!({"input_tokens": 150_000});
    write_jsonl(&project.join("S3.jsonl"), &[pick]);
    set_age(&project.join("S3.jsonl"), Duration::from_secs(2 * 60 * 60));

    write_jsonl(
        &project.join("S4.jsonl"),
        &[assistant(
            "claude-opus-5",
            "tool_use",
            serde_json::json!([
        {"type": "tool_use", "id": "r1", "name": "Read", "input": {"file_path": "/n/a.rs"}}]),
        )],
    );
    claude
}

/// `list`'s sessions by name, as the page receives them, with each one's question.
fn listed(claude: &Path) -> BTreeMap<String, (Value, Option<String>)> {
    list(claude, &claude.join("usage"))
        .into_iter()
        .map(|s| {
            (
                s.name.clone().unwrap(),
                (serde_json::to_value(&s).unwrap(), s.question),
            )
        })
        .collect()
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

/// A transcript of `rounds` rounds after a task: the agent's text, then a Read call and its result. Its messages are
/// the task and each round's text.
fn rounds(rounds: usize) -> Vec<Value> {
    let mut records = vec![prompt("task", false, "Do the task")];
    for i in 1..=rounds {
        records.extend([
            said(&format!("s{i}"), false, &format!("Step {i}")),
            read_call(&format!("c{i}"), &format!("t{i}")),
            result(&format!("r{i}"), &format!("t{i}")),
        ]);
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
    (
        page.entries.iter().map(|e| e.key.clone()).collect(),
        page.start,
        page.end,
    )
}

/// The byte offset where line `n` (from 0) of `records`, written by `write_jsonl`, starts.
fn line_start(records: &[Value], n: usize) -> u64 {
    records[..n]
        .iter()
        .map(|r| r.to_string().len() as u64 + 1)
        .sum()
}

fn appended(path: &Path, text: &str) {
    use std::io::Write;
    std::fs::OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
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

/// `(title, url, published_at, key)` of each artifact `scan` has found.
fn found(scan: &ArtifactScan) -> Vec<(String, String, Option<String>, String)> {
    scan.found
        .iter()
        .map(|a| {
            (
                a.title.clone(),
                a.url.clone(),
                a.published_at.clone(),
                a.key.clone(),
            )
        })
        .collect()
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

/// What `add_usage` makes of `lines`, starting from nothing.
fn usage_of(lines: Vec<Value>, main: bool) -> Usage {
    let mut u = Usage::default();
    add_usage(&mut u, lines.into_iter(), main, &mut HashSet::new());
    u
}

fn answer(
    time: Option<&str>,
    id: &str,
    model: &str,
    usage: Option<Value>,
    content: Value,
) -> Value {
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

type Transcript = (
    Option<String>,
    bool,
    bool,
    Option<String>,
    Option<Asked>,
    Option<Cold>,
    Option<u64>,
);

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

/// The UTC time of unix time `secs`, as Claude Code writes it, by Howard Hinnant's `civil_from_days`.
fn iso(secs: i64) -> String {
    let (days, rest) = (secs.div_euclid(86_400) + 719_468, secs.rem_euclid(86_400));
    let era = days.div_euclid(146_097);
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// A Bash call's result that started background task `id` at `time`; `timed_out` when the command ran past its
/// timeout and was moved to the background, with what it had printed so far.
fn task_started(id: &str, time: &str, timed_out: bool) -> Value {
    let stdout = if timed_out {
        "mutants: 120 of 400 tested"
    } else {
        ""
    };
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

/// The background tasks `records` start and end.
fn tasks_of(records: &[Value]) -> BackgroundTasks {
    let mut tasks = BackgroundTasks::default();
    records.iter().for_each(|v| tasks.note_record(v));
    tasks
}

/// Whether `records` leave a background task the session waits on open at `now`.
fn open_at(records: &[Value], now: &str) -> bool {
    tasks_of(records).any_working(unix_secs(now).unwrap())
}

const STARTED: &str = "2026-01-01T00:00:00.000Z";
