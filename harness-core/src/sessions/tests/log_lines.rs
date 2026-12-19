use super::*;

#[test]
fn a_compaction_is_one_marker_and_keeps_the_turns_before_it() {
    // After a compaction Claude Code writes listings of its tools and skills, about 30 KiB each, that the log never shows.
    let listing = |uuid: &str| serde_json::json!({"type": "attachment", "uuid": uuid, "attachment": {"type": "skill_listing", "content": "x".repeat(30 * 1024)}});
    let mut records = vec![
        prompt("task", false, "Do the task"),
        said("s1", false, "On it."),
        prompt("q", false, "And this?"),
        said("s2", false, "Done."),
    ];
    records.extend(compaction("boundary", "summary"));
    records.extend((0..9).map(|i| listing(&format!("l{i}"))));
    records.push(prompt("after", false, "Next"));
    let got = log_of("log-compacted", LOG_ID, &records);
    assert_eq!(
        got,
        serde_json::json!([
            {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
            {"key": "s1:0", "time": null, "kind": "text", "text": "On it."},
            {"key": "q:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": "And this?"},
            {"key": "s2:0", "time": null, "kind": "text", "text": "Done."},
            {"key": "boundary", "time": "2026-01-02T00:00:00Z", "kind": "compacted"},
            {"key": "after:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": "Next"},
        ])
    );
}

#[test]
fn a_compactions_summary_is_not_shown_as_a_message() {
    let mut records = vec![prompt("task", false, "Do the task")];
    records.extend(compaction("boundary", "summary"));
    let got = log_of("log-summary", LOG_ID, &records);
    assert_eq!(
        got,
        serde_json::json!([
            {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
            {"key": "boundary", "time": "2026-01-02T00:00:00Z", "kind": "compacted"},
        ])
    );
}

#[test]
fn the_first_message_of_a_log_read_from_its_start_is_the_task() {
    let got = log_of(
        "log-task-tail",
        LOG_ID,
        &[
            prompt("task", false, "Do the task"),
            said("s", false, "On it."),
        ],
    );
    assert_eq!(
        got,
        serde_json::json!([
            {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
            {"key": "s:0", "time": null, "kind": "text", "text": "On it."},
        ])
    );
}

#[test]
fn a_message_harness_wrote_is_marked_auto_without_its_horse() {
    let records = [
        prompt("a", false, "🐴 Do the task\n"),
        prompt("b", false, "Typed 🐴 here"),
    ];
    let got = log_of("log-auto", LOG_ID, &records);
    assert_eq!(
        got,
        serde_json::json!([
            {"key": "a:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task", "auto": true},
            {"key": "b:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": "Typed 🐴 here"},
        ])
    );
}

#[test]
fn an_interrupt_is_its_own_entry_not_a_message() {
    let records = [
        prompt("p", false, "Do it"),
        prompt("i", false, "[Request interrupted by user]\n"),
    ];
    let got = log_of("log-interrupt", LOG_ID, &records);
    assert_eq!(
        got,
        serde_json::json!([
            {"key": "p:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do it"},
            {"key": "i:0", "time": "2026-01-02T00:00:00Z", "kind": "interrupted"},
        ])
    );
}

#[test]
fn a_pane_agents_log_leaves_out_its_sidechain_records() {
    let records = [
        said("side", true, "Someone else"),
        said("own", false, "Mine"),
    ];
    let got = log_of("log-mate", LOG_ID, &records);
    assert_eq!(
        got,
        serde_json::json!([{"key": "own:0", "time": null, "kind": "text", "text": "Mine"}])
    );
}

#[test]
fn log_lines_shows_prompts_and_queued_messages() {
    let lines = |v: Value| serde_json::to_value(log_lines(&v, &HashMap::new())).unwrap();
    let typed = serde_json::json!({"type": "user", "uuid": "u", "timestamp": "T", "message": {"content": [
        {"type": "text", "text": " First "}, {"type": "image"}, {"type": "text"}, {"type": "text", "text": "<system-reminder>x"}, {"type": "text", "text": "Second"}]}});
    assert_eq!(
        lines(typed),
        serde_json::json!([
            {"key": "u:0", "time": "T", "kind": "message", "text": "First"},
            {"key": "u:1", "time": "T", "kind": "message", "text": "Second"},
        ])
    );
    let queued = serde_json::json!({"type": "attachment", "uuid": "q", "attachment": {"type": "queued_command", "prompt": "Also this"}, "message": {"content": "not this"}});
    assert_eq!(
        lines(queued),
        serde_json::json!([{"key": "q:0", "time": null, "kind": "message", "text": "Also this"}])
    );
    let queued_blocks = serde_json::json!({"type": "attachment", "uuid": "q", "attachment": {"type": "queued_command", "prompt": [{"type": "text", "text": "Block"}]}});
    assert_eq!(
        lines(queued_blocks),
        serde_json::json!([{"key": "q:0", "time": null, "kind": "message", "text": "Block"}])
    );
    let other = serde_json::json!({"type": "attachment", "uuid": "o", "attachment": {"type": "file", "prompt": "x"}, "message": {"content": [{"type": "text", "text": "x"}]}});
    assert_eq!(lines(other), serde_json::json!([]));
    let no_uuid = serde_json::json!({"type": "user", "message": {"content": "Hi"}});
    assert_eq!(
        lines(no_uuid),
        serde_json::json!([{"key": ":0", "time": null, "kind": "message", "text": "Hi"}])
    );
    let system = serde_json::json!({"type": "system", "uuid": "s", "message": {"content": [{"type": "text", "text": "x"}]}});
    assert_eq!(lines(system), serde_json::json!([]));
}

#[test]
fn log_lines_shows_an_answers_text_and_skips_other_blocks() {
    let v = serde_json::json!({"type": "assistant", "uuid": "a", "timestamp": "T", "message": {"content": [
        {"type": "thinking", "thinking": "hm"}, {"type": "text", "text": "  Done.\n"}, {"type": "text"}, {"text": "untyped"},
        {"type": "tool_use", "id": "t1", "input": {"command": "ls"}}]}});
    assert_eq!(
        serde_json::to_value(log_lines(&v, &HashMap::new())).unwrap(),
        serde_json::json!([
            {"key": "a:1", "time": "T", "kind": "text", "text": "Done."},
        ])
    );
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
    let keys = [
        "file_path",
        "command",
        "pattern",
        "to",
        "description",
        "prompt",
        "query",
        "url",
        "path",
        "skill",
    ];
    for (i, k) in keys.iter().enumerate() {
        let mut input = serde_json::Map::new();
        for later in &keys[i..] {
            input.insert(later.to_string(), format!("by {later}").into());
        }
        assert_eq!(call(None, input.into()), format!("by {k}"));
    }
    assert_eq!(
        call(None, serde_json::json!({"file_path": 3, "command": "ls"})),
        "ls"
    );
    assert_eq!(call(None, serde_json::json!({"other": "x"})), "");
    assert_eq!(
        call(
            None,
            serde_json::json!({"command": "\n  \n  make all  \nmake test"})
        ),
        "make all"
    );
    assert_eq!(call(None, serde_json::json!({"command": "\n \n"})), "");
    assert_eq!(
        call(Some("/w"), serde_json::json!({"file_path": "/w/src/a.rs"})),
        "src/a.rs"
    );
    assert_eq!(
        call(Some("/w"), serde_json::json!({"file_path": "/wx/a.rs"})),
        "/wx/a.rs"
    );
    assert_eq!(
        call(Some("/w"), serde_json::json!({"file_path": "/other/a.rs"})),
        "/other/a.rs"
    );
    assert_eq!(
        call(Some(""), serde_json::json!({"file_path": "/a.rs"})),
        "/a.rs"
    );
    assert_eq!(call(None, serde_json::json!({"file_path": "a.rs"})), "a.rs");
    let long = "é".repeat(201);
    assert_eq!(
        call(None, serde_json::json!({"command": long})),
        format!("{}…", "é".repeat(200))
    );
    let exact = "é".repeat(200);
    assert_eq!(
        call(None, serde_json::json!({"command": exact.clone()})),
        exact
    );
}

#[test]
fn log_lines_shows_a_calls_change_and_result() {
    let edit = serde_json::json!({"type": "assistant", "uuid": "a", "message": {"content": [
        {"type": "tool_use", "id": "e1", "name": "Edit", "input": {"file_path": "a.rs", "old_string": "x", "new_string": "y"}}]}});
    let patch = serde_json::json!([{"oldStart": 3, "lines": [" a", "-x", "+y"]}]);
    let done = serde_json::json!({"type": "user", "toolUseResult": {"structuredPatch": patch}, "message": {"content": [{"type": "tool_result", "tool_use_id": "e1", "content": "Edited"}]}});
    let lines =
        |results: &HashMap<&str, &Value>| serde_json::to_value(log_lines(&edit, results)).unwrap();
    assert_eq!(
        lines(&HashMap::new()),
        serde_json::json!([{"key": "a:0", "time": null, "kind": "tool", "name": "Edit", "arg": "a.rs",
        "diff": [{"lines": ["-x", "+y"]}]}])
    );
    assert_eq!(
        lines(&HashMap::from([("e1", &done)])),
        serde_json::json!([{"key": "a:0", "time": null, "kind": "tool", "name": "Edit", "arg": "a.rs",
        "diff": patch, "result": "Edited"}])
    );
    // A call that changes nothing keeps its key when its result lands.
    let read = serde_json::json!({"type": "assistant", "uuid": "r", "message": {"content": [{"type": "tool_use", "id": "r1", "name": "Read", "input": {"file_path": "a.rs"}}]}});
    let read_done = serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "r1", "content": [{"type": "text", "text": "fn a"}]}]}});
    assert_eq!(
        serde_json::to_value(log_lines(&read, &HashMap::from([("r1", &read_done)]))).unwrap(),
        serde_json::json!([{"key": "r:0", "time": null, "kind": "tool", "name": "Read", "arg": "a.rs", "result": "fn a"}])
    );
}

#[test]
fn log_lines_answers_a_question_with_what_the_model_was_told_when_unanswered() {
    let call = serde_json::json!({"type": "assistant", "uuid": "a", "message": {"content": [{"type": "tool_use", "id": "q1", "name": "AskUserQuestion", "input": {"questions": [
        {"question": "One?", "header": "H1"}, {"question": "Two?"}, {"header": "H3"}]}}]}});
    let declined = serde_json::json!({"type": "user", "toolUseResult": {"answers": {"One?": "Yes", "Two?": 3}},
        "message": {"content": [{"type": "tool_result", "tool_use_id": "q1", "content": "The user declined."}]}});
    let got = serde_json::to_value(log_lines(&call, &HashMap::from([("q1", &declined)]))).unwrap();
    assert_eq!(
        got,
        serde_json::json!([{"key": "a:0", "time": null, "kind": "answered", "questions": [
            {"header": "H1", "question": "One?", "answer": "Yes"},
            {"header": "", "question": "Two?", "answer": "The user declined."},
            {"header": "H3", "question": "", "answer": "The user declined."},
        ]}])
    );
    let no_input = serde_json::json!({"type": "assistant", "uuid": "a", "message": {"content": [{"type": "tool_use", "id": "q1", "name": "AskUserQuestion"}]}});
    assert_eq!(
        serde_json::to_value(log_lines(&no_input, &HashMap::from([("q1", &declined)]))).unwrap(),
        serde_json::json!([{"key": "a:0", "time": null, "kind": "answered", "questions": []}])
    );
    let no_id = serde_json::json!({"type": "assistant", "uuid": "a", "message": {"content": [{"type": "tool_use", "name": "AskUserQuestion"}]}});
    let blank_id = serde_json::json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "x"}]}});
    assert_eq!(
        serde_json::to_value(log_lines(&no_id, &HashMap::from([("", &blank_id)]))).unwrap()[0]
            ["kind"],
        "answered"
    );
}

#[test]
fn a_plain_log_has_who_said_what_and_leaves_out_markers_and_untimed_entries() {
    let at = |n: u8| Some(format!("2026-12-14T10:0{n}:00Z"));
    let entry = |time: Option<String>, kind| Entry {
        key: String::new(),
        time,
        kind,
    };
    let answered = Answered {
        header: "H".into(),
        question: "Which?".into(),
        answer: "This".into(),
    };
    let log = [
        entry(
            at(0),
            Kind::Task {
                text: "fix it".into(),
                auto: false,
            },
        ),
        entry(
            at(1),
            Kind::Message {
                text: "and test it".into(),
                auto: false,
            },
        ),
        entry(
            at(1),
            Kind::Task {
                text: "work here".into(),
                auto: true,
            },
        ),
        entry(
            at(1),
            Kind::Message {
                text: "checks failed".into(),
                auto: true,
            },
        ),
        entry(
            at(2),
            Kind::Text {
                text: "Done.".into(),
            },
        ),
        entry(
            at(3),
            Kind::Tool {
                name: "Bash".into(),
                arg: "ls".into(),
                diff: None,
                result: None,
            },
        ),
        entry(
            at(4),
            Kind::Answered {
                questions: vec![answered],
            },
        ),
        entry(at(6), Kind::Interrupted),
        entry(at(7), Kind::Compacted),
        entry(None, Kind::Text { text: "raw".into() }),
    ];
    let texts: Vec<String> = plain_log(&log).into_iter().map(|(_, t)| t).collect();
    assert_eq!(
        texts,
        [
            "User: fix it",
            "User: and test it",
            "Harness: work here",
            "Harness: checks failed",
            "Claude: Done.",
            "Tool: Bash ls",
            "Asked: Which?\nAnswer: This"
        ]
    );
    assert_eq!(plain_log(&log)[6].0, "2026-12-14T10:04:00Z");
}

const SIZE_NOTE: &str = "[Image: original 2880x1800, displayed at 2420x1512. Multiply coordinates by 1.19 to map to original image.]";

fn meta(uuid: &str, content: Value) -> Value {
    serde_json::json!({"type": "user", "uuid": uuid, "isMeta": true, "timestamp": "2026-01-02T00:00:00Z", "message": {"role": "user", "content": content}})
}

#[test]
fn the_size_note_claude_code_writes_after_reading_an_image_is_not_a_message() {
    let image = serde_json::json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "x"}});
    let records = [
        prompt("task", false, "Do the task"),
        meta("note", SIZE_NOTE.into()),
        meta(
            "blocks",
            serde_json::json!([image, {"type": "text", "text": SIZE_NOTE}]),
        ),
    ];
    let got = log_of("log-image-note-meta", LOG_ID, &records);
    assert_eq!(
        got,
        serde_json::json!([{"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"}])
    );
}

#[test]
fn a_size_note_without_is_meta_is_not_a_message() {
    let got = log_of(
        "log-image-note",
        LOG_ID,
        &[
            prompt("task", false, "Do the task"),
            prompt("note", false, SIZE_NOTE),
        ],
    );
    assert_eq!(
        got,
        serde_json::json!([{"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"}])
    );
}

#[test]
fn claude_codes_other_meta_records_are_not_messages() {
    let skill = meta(
        "skill",
        "Base directory for this skill: /x\n\n# Skill".into(),
    );
    let got = log_of(
        "log-meta-skill",
        LOG_ID,
        &[prompt("task", false, "Do the task"), skill],
    );
    assert_eq!(
        got,
        serde_json::json!([{"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"}])
    );
}

#[test]
fn a_prompt_with_an_attached_image_line_is_still_a_message() {
    let text = "Look at this\n[Image: source: /Users/x/Library/Application Support/dev.harness.desktop/attachments/x.png]";
    let got = log_of(
        "log-image-prompt",
        LOG_ID,
        &[
            prompt("task", false, "Do the task"),
            prompt("q", false, text),
        ],
    );
    assert_eq!(
        got,
        serde_json::json!([
            {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
            {"key": "q:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": text},
        ])
    );
}

#[test]
fn a_message_quoting_a_size_note_is_still_a_message() {
    for text in [
        format!("{SIZE_NOTE}\nWhy does the log show this?"),
        format!("{SIZE_NOTE} why?"),
    ] {
        let got = log_of(
            "log-quoted-note",
            LOG_ID,
            &[
                prompt("task", false, "Do the task"),
                prompt("q", false, &text),
            ],
        );
        assert_eq!(
            got,
            serde_json::json!([
                {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
                {"key": "q:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": text},
            ])
        );
    }
}

#[test]
fn a_picture_pasted_alone_still_shows_its_path() {
    // Claude Code saves a picture pasted with no text as an image block, then a meta record naming its temp file.
    let path = "[Image: source: /private/tmp/claude-501/-x/s/images/1.png, original 2132x632, displayed at 2000x593. Multiply coordinates by 1.07 to map to original image.]";
    let pasted = meta(
        "pasted",
        serde_json::json!([{"type": "text", "text": path}]),
    );
    let got = log_of(
        "log-pasted-image",
        LOG_ID,
        &[prompt("task", false, "Do the task"), pasted],
    );
    assert_eq!(
        got,
        serde_json::json!([
            {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
            {"key": "pasted:0", "time": "2026-01-02T00:00:00Z", "kind": "message", "text": path},
        ])
    );
}
