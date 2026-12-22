use super::*;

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
    assert_eq!(
        (
            q.len(),
            q[0].header.as_str(),
            q[0].multi_select,
            q[1].multi_select
        ),
        (2, "Colour", false, true)
    );
    assert_eq!(
        (
            q[0].options[1].label.as_str(),
            q[0].options[1].description.as_str()
        ),
        ("Blue", "cool")
    );
    assert_eq!(
        (
            q[1].options[0].label.as_str(),
            q[1].options[0].description.as_str()
        ),
        ("Apple", "")
    );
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
    let question = |q: &str, h: &str| {
        serde_json::json!({"question": q, "header": h, "multiSelect": false, "options": [
        {"label": "Files on a volume (Recommended)", "description": "The phases stay as they are."},
        {"label": "Straight into Postgres", "description": "Each phase is rewritten to read and write tables."}]})
    };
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
    assert_eq!(
        asked
            .questions
            .iter()
            .map(|q| q.header.as_str())
            .collect::<Vec<_>>(),
        ["Record", "Trigger", "Hand inputs"]
    );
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
    assert_eq!(
        got,
        serde_json::json!([{"key": "a:0", "time": null, "kind": "answered",
        "questions": [{"header": "Colour", "question": "Pick a colour?", "answer": "Blue"}]}])
    );
}

#[test]
fn a_conversation_not_yet_written_has_an_empty_log() {
    let claude = std::env::temp_dir().join(format!("harness-log-{}", std::process::id()));
    std::fs::create_dir_all(claude.join("projects/-x")).unwrap();
    let id = "794235d1-a93c-4c81-a603-a59a6a9703b4";
    // A worker started with `--session-id` before Claude Code writes its first line.
    assert!(transcript_log(&claude, id, id, Cursor::Open)
        .unwrap()
        .entries
        .is_empty());
    // An agent of a session that cannot be found is still an error.
    assert!(transcript_log(&claude, id, "other", Cursor::Open).is_err());
    std::fs::remove_dir_all(&claude).unwrap();
}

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
    assert_eq!(
        model(&[end("m1"), end("<synthetic>")]).as_deref(),
        Some("m1")
    );
    let user = serde_json::json!({"type": "user", "message": {"model": "u", "content": "hi"}});
    assert_eq!(model(&[end("m1"), user]).as_deref(), Some("m1"));
    let no_model = serde_json::json!({"type": "assistant", "message": {"content": []}});
    assert_eq!(model(&[end("m1"), no_model]).as_deref(), Some("m1"));
    assert_eq!(model(&[]), None);
}

#[test]
fn read_transcript_is_working_until_the_last_turn_ends() {
    let working =
        |records: &[Value], age: Duration| transcript_state("transcript-working", records, age).1;
    assert!(working(&[reply("m", "tool_use".into(), text("x"))], NOW));
    assert!(working(&[reply("m", Value::Null, text("x"))], NOW));
    assert!(!working(&[reply("m", "end_turn".into(), text("x"))], NOW));
    assert!(!working(&[reply("m", "max_tokens".into(), text("x"))], NOW));
    // A transcript not written for 15 minutes is idle, mid-turn or not.
    assert!(!working(
        &[reply("m", "tool_use".into(), text("x"))],
        Duration::from_secs(16 * 60)
    ));
    assert!(working(
        &[reply("m", "tool_use".into(), text("x"))],
        Duration::from_secs(14 * 60)
    ));
    // A prompt waits on the answer, unless it is the interrupt notice.
    let prompt =
        |content: Value| serde_json::json!({"type": "user", "message": {"content": content}});
    assert!(working(&[prompt("Go".into())], NOW));
    assert!(working(
        &[prompt(
            serde_json::json!([{"type": "tool_result", "content": "[Request interrupted"}])
        )],
        NOW
    ));
    assert!(!working(
        &[prompt("[Request interrupted by user]".into())],
        NOW
    ));
    assert!(!working(
        &[prompt(
            serde_json::json!([{"type": "image"}, {"type": "text", "text": "[Request interrupted by user for tool use]"}])
        )],
        NOW
    ));
    assert!(working(
        &[prompt(
            serde_json::json!([{"type": "text", "text": "Go [Request interrupted"}])
        )],
        NOW
    ));
    // Records that are not turns are passed over.
    let end = reply("m", "end_turn".into(), text("x"));
    let mut side = prompt("Go".into());
    side["isSidechain"] = true.into();
    assert!(!working(&[end.clone(), side], NOW));
    let mut not_side = prompt("Go".into());
    not_side["isSidechain"] = false.into();
    assert!(working(&[end.clone(), not_side], NOW));
    assert!(!working(
        &[
            end.clone(),
            prompt("<command-name>/clear</command-name>".into())
        ],
        NOW
    ));
    assert!(!working(
        &[
            end.clone(),
            serde_json::json!({"type": "system", "message": {"content": "x"}})
        ],
        NOW
    ));
    assert!(!working(
        &[end, serde_json::json!({"type": "attachment"})],
        NOW
    ));
    assert!(!working(&[], NOW));
}

#[test]
fn in_turn_is_true_mid_turn_and_without_a_transcript_and_false_once_the_turn_ends() {
    let dir = fresh_dir("in-turn");
    assert!(in_turn(&dir, "s"));
    write_jsonl(
        &dir.join("s.jsonl"),
        &[reply("m", "tool_use".into(), text("x"))],
    );
    assert!(in_turn(&dir, "s"));
    write_jsonl(
        &dir.join("s.jsonl"),
        &[reply("m", "end_turn".into(), text("x"))],
    );
    assert!(!in_turn(&dir, "s"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn read_transcript_is_asking_on_a_question_call_or_an_idle_question() {
    let state = |records: &[Value]| {
        let (_, working, asking, question, ..) =
            transcript_state("transcript-asking", records, NOW);
        (working, asking, question)
    };
    let end = |content: Value| reply("m", "end_turn".into(), content);
    assert_eq!(
        state(&[end(text("Done.\n\nShall I push?\n\n"))]),
        (false, true, Some("Shall I push?".into()))
    );
    assert_eq!(
        state(&[end(text("Push it **now?**_)\"'”’ \n"))]),
        (false, true, Some("Push it **now?**_)\"'”’ ".into()))
    );
    assert_eq!(state(&[end(text("Done."))]), (false, false, None));
    assert_eq!(state(&[end(text("Why? Because.\n"))]), (false, false, None));
    // The last text block counts, whatever comes after it.
    let blocks = serde_json::json!([{"type": "text", "text": "Ready?"}, {"type": "text"}, {"type": "text", "text": "Pushed."}, {"type": "tool_use", "name": "Read"}]);
    assert_eq!(state(&[end(blocks)]), (false, false, None));
    let blocks = serde_json::json!([{"type": "text", "text": "Pushed."}, {"type": "text", "text": "Next?"}, {"type": "thinking", "text": "Hm."}]);
    assert_eq!(state(&[end(blocks)]), (false, true, Some("Next?".into())));
    // A question while working is not asking yet.
    assert_eq!(
        state(&[reply("m", "tool_use".into(), text("Shall I?"))]),
        (true, false, None)
    );
    // A prompt ending in a question is the user's.
    assert_eq!(
        state(&[
            serde_json::json!({"type": "user", "message": {"content": [{"type": "text", "text": "Why?"}]}})
        ]),
        (true, false, None)
    );
    let ask_call = serde_json::json!([{"type": "text", "text": "Thinking about it."}, {"type": "tool_use", "name": "AskUserQuestion", "input": {"questions": [{"question": "Pick?"}]}}]);
    assert_eq!(
        state(&[reply("m", "tool_use".into(), ask_call)]),
        (true, true, Some("Pick?".into()))
    );
    // A question call with no questions gives the last line of its text.
    let ask_empty = serde_json::json!([{"type": "text", "text": "Over to you.\nYour call.\n  \n"}, {"type": "tool_use", "name": "AskUserQuestion", "input": {}}]);
    assert_eq!(
        state(&[reply("m", "tool_use".into(), ask_empty)]),
        (true, true, Some("Your call.".into()))
    );
    let ask_bare = serde_json::json!([{"type": "tool_use", "name": "AskUserQuestion"}]);
    assert_eq!(
        state(&[reply("m", "tool_use".into(), ask_bare)]),
        (true, true, None)
    );
    let ask_blank = serde_json::json!([{"type": "text", "text": "\n \n"}, {"type": "tool_use", "name": "AskUserQuestion"}]);
    assert_eq!(
        state(&[reply("m", "tool_use".into(), ask_blank)]),
        (true, true, None)
    );
    let other_call = serde_json::json!([{"type": "text", "name": "AskUserQuestion", "text": "x"}, {"type": "tool_use", "name": "Read"}]);
    assert_eq!(
        state(&[reply("m", "tool_use".into(), other_call)]),
        (true, false, None)
    );
    // A Bash call that waits for a secret, and calls that only look like one.
    let bash = |command: &str| {
        reply(
            "m",
            "tool_use".into(),
            serde_json::json!([{"type": "tool_use", "name": "Bash", "input": {"command": command}}]),
        )
    };
    assert_eq!(
        state(&[bash("harness secret request KEY why")]),
        (true, true, None)
    );
    assert_eq!(
        state(&[bash("harness secret done /tmp/x")]),
        (true, false, None)
    );
    assert_eq!(
        state(&[bash("tool secret request KEY")]),
        (true, false, None)
    );
    assert_eq!(
        state(&[bash("harness secret request")]),
        (true, false, None)
    );
    let not_bash = reply(
        "m",
        "tool_use".into(),
        serde_json::json!([{"type": "tool_use", "name": "Run", "input": {"command": "harness secret request K"}}]),
    );
    assert_eq!(state(&[not_bash]), (true, false, None));
    let not_call = reply(
        "m",
        "tool_use".into(),
        serde_json::json!([{"type": "text", "name": "Bash", "input": {"command": "harness secret request K"}}]),
    );
    assert_eq!(state(&[not_call]), (true, false, None));
}

#[test]
fn read_transcript_gives_an_unanswered_question_call_with_its_time() {
    let asked = |records: &[Value]| transcript_state("transcript-asked", records, NOW).4;
    let call = |questions: Value| {
        reply(
            "m",
            "tool_use".into(),
            serde_json::json!([{"type": "tool_use", "name": "AskUserQuestion", "input": {"questions": questions}}]),
        )
    };
    let got = asked(&[call(serde_json::json!([{"question": "Pick?"}]))]).unwrap();
    assert_eq!(
        (got.time.as_str(), got.questions.len(), got.screen),
        ("T", 1, false)
    );
    assert_eq!(asked(&[call(serde_json::json!([]))]), None);
    assert_eq!(asked(&[call(serde_json::json!("not a list"))]), None);
    assert_eq!(
        asked(&[reply("m", "end_turn".into(), text("Ready?"))]),
        None
    );
}

#[test]
fn read_transcript_counts_the_context_the_next_message_resends() {
    let state = |records: &[Value], age: Duration| {
        let (.., cold, tokens) = transcript_state("transcript-context", records, age);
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
    assert_eq!(
        state(&[used("m", big.clone())], hours(2)),
        (Some((120, 100_011)), Some(100_011))
    );
    assert_eq!(
        state(&[used("m", big.clone())], hours(1) + Duration::from_secs(5)),
        (Some((60, 100_011)), Some(100_011))
    );
    assert_eq!(
        state(
            &[used("m", big.clone())],
            hours(1) - Duration::from_secs(60)
        ),
        (None, Some(100_011))
    );
    // Exactly the threshold is not cold.
    assert_eq!(
        state(
            &[used("m", serde_json::json!({"input_tokens": 100_000}))],
            hours(2)
        ),
        (None, Some(100_000))
    );
    assert_eq!(
        state(
            &[used("m", serde_json::json!({"input_tokens": 100_001}))],
            hours(2)
        ),
        (Some((120, 100_001)), Some(100_001))
    );
    // The newest record with usage counts; synthetic notices, sidechains, prompts and records without usage do not.
    let mut side = used("m", serde_json::json!({"input_tokens": 9}));
    side["isSidechain"] = true.into();
    let mut prompt = used("m", serde_json::json!({"input_tokens": 8}));
    prompt["type"] = "user".into();
    let records = [
        used("m", serde_json::json!({"input_tokens": 5})),
        used("<synthetic>", serde_json::json!({"input_tokens": 7})),
        side,
        prompt,
        used("m", serde_json::json!("none")),
        reply("m", "end_turn".into(), text("ok")),
    ];
    assert_eq!(state(&records, NOW), (None, Some(5)));
    // A compaction newer than the last request: its summary is what is sent.
    let compact = serde_json::json!({"type": "system", "subtype": "compact_boundary", "compactMetadata": {"postTokens": 200_000}});
    assert_eq!(
        state(&[used("m", big.clone()), compact.clone()], hours(2)),
        (Some((120, 200_000)), Some(200_000))
    );
    let bare = serde_json::json!({"type": "system", "subtype": "compact_boundary"});
    assert_eq!(state(&[used("m", big.clone()), bare], NOW), (None, Some(0)));
    let mut side_compact = compact;
    side_compact["isSidechain"] = true.into();
    assert_eq!(
        state(&[used("m", big), side_compact], NOW),
        (None, Some(100_011))
    );
    assert_eq!(
        state(&[reply("m", "end_turn".into(), text("ok"))], hours(2)),
        (None, None)
    );
}
