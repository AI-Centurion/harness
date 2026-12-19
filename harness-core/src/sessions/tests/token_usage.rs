use super::*;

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
    assert_eq!(
        (u.model.as_deref(), u.tokens, u.agent_secs),
        (Some("m2"), [3, 6, 7, 11], 30.0)
    );
    assert_eq!(
        u.tools.into_iter().collect::<Vec<_>>(),
        [
            (("Bash".into(), "cargo".into()), 1),
            (("Read".into(), String::new()), 1)
        ]
    );
    assert_eq!(unix_secs("1970-01-02T00:01:01.5Z"), Some(86_461.5));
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
        answer(
            None,
            "e",
            "m",
            None,
            serde_json::json!([{"type": "tool_use", "id": "t4", "input": {}}, {"type": "text", "id": "t5", "name": "Read"}]),
        ),
    ];
    let u = usage_of(lines, true);
    assert_eq!(
        u.tools.into_iter().collect::<Vec<_>>(),
        [
            ((String::new(), String::new()), 1),
            (("Bash".into(), String::new()), 2),
            (("Bash".into(), "make".into()), 1),
        ]
    );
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
        answer(
            None,
            "e",
            "m",
            Some(serde_json::json!("not an object")),
            serde_json::json!([]),
        ),
        answer(
            None,
            "f",
            "m",
            Some(serde_json::json!({"output_tokens": 5})),
            serde_json::json!([]),
        ),
        // A synthetic notice is not an answer.
        answer(
            None,
            "g",
            "<synthetic>",
            Some(usage(100)),
            serde_json::json!([]),
        ),
        serde_json::json!({"type": "user", "requestId": "r", "message": {"id": "h", "usage": usage(100)}}),
    ];
    let u = usage_of(lines, true);
    assert_eq!(u.tokens, [10, 105, 1000, 10_000]);
}

#[test]
fn add_usage_takes_the_newest_model_of_the_main_transcript_only() {
    let model = |lines: Vec<Value>, main: bool| usage_of(lines, main).model;
    let said = |m: &str| answer(None, "a", m, None, serde_json::json!([]));
    assert_eq!(
        model(vec![said("m1"), said("m2")], true).as_deref(),
        Some("m2")
    );
    // A record with no model keeps the one before.
    let mut none = said("x");
    none["message"].as_object_mut().unwrap().remove("model");
    assert_eq!(model(vec![said("m1"), none], true).as_deref(), Some("m1"));
    let mut side = said("m3");
    side["isSidechain"] = true.into();
    assert_eq!(
        model(vec![said("m1"), side.clone()], true).as_deref(),
        Some("m1")
    );
    let mut not_side = said("m4");
    not_side["isSidechain"] = false.into();
    assert_eq!(
        model(vec![said("m1"), not_side], true).as_deref(),
        Some("m4")
    );
    assert_eq!(
        model(vec![said("m1"), said("<synthetic>")], true).as_deref(),
        Some("m1")
    );
    assert_eq!(model(vec![said("m1")], false), None);
}

#[test]
fn add_usage_times_each_turn_from_its_prompt_to_its_last_answer() {
    let t = |s: &str| format!("2026-12-06T10:00:{s}Z");
    let said = |at: &str| answer(Some(&t(at)), "a", "m", None, serde_json::json!([]));
    let secs = |lines: Vec<Value>, main: bool| usage_of(lines, main).agent_secs;
    assert_eq!(
        secs(
            vec![ask(&t("00"), "go".into()), said("05"), said("07.5")],
            true
        ),
        7.5
    );
    // Two turns; an answer without a time keeps the turn's last time.
    let untimed = answer(None, "a", "m", None, serde_json::json!([]));
    assert_eq!(
        secs(
            vec![
                ask(&t("00"), "go".into()),
                said("04"),
                untimed,
                ask(&t("10"), "more".into()),
                said("13")
            ],
            true
        ),
        7.0
    );
    // A prompt with no answer after it, and an answer before any prompt, add nothing.
    assert_eq!(
        secs(vec![said("01"), ask(&t("02"), "go".into())], true),
        0.0
    );
    // An answer timed before its prompt adds nothing.
    assert_eq!(
        secs(vec![ask(&t("10"), "go".into()), said("04")], true),
        0.0
    );
    // A prompt with a text block counts; tool results, meta and sidechain records, and slash commands do not.
    let blocks = serde_json::json!([{"type": "image"}, {"type": "text", "text": "look"}]);
    assert_eq!(
        secs(
            vec![
                ask(&t("00"), "go".into()),
                said("02"),
                ask(&t("10"), blocks),
                said("13")
            ],
            true
        ),
        5.0
    );
    let tool_result = serde_json::json!([{"type": "tool_result", "content": "x"}]);
    assert_eq!(
        secs(
            vec![
                ask(&t("00"), "go".into()),
                said("02"),
                ask(&t("10"), tool_result),
                said("13")
            ],
            true
        ),
        13.0
    );
    let mut meta = ask(&t("10"), "meta".into());
    meta["isMeta"] = true.into();
    assert_eq!(
        secs(
            vec![ask(&t("00"), "go".into()), said("02"), meta, said("13")],
            true
        ),
        13.0
    );
    let mut not_meta = ask(&t("10"), "real".into());
    not_meta["isMeta"] = false.into();
    not_meta["isSidechain"] = false.into();
    assert_eq!(
        secs(
            vec![ask(&t("00"), "go".into()), said("02"), not_meta, said("13")],
            true
        ),
        5.0
    );
    let mut side = ask(&t("10"), "side".into());
    side["isSidechain"] = true.into();
    assert_eq!(
        secs(
            vec![ask(&t("00"), "go".into()), said("02"), side, said("13")],
            true
        ),
        13.0
    );
    assert_eq!(
        secs(
            vec![
                ask(&t("00"), "go".into()),
                said("02"),
                ask(&t("10"), "<command-name>".into()),
                said("13")
            ],
            true
        ),
        13.0
    );
    assert_eq!(
        secs(
            vec![
                ask(&t("00"), "go".into()),
                said("02"),
                ask(&t("10"), 7.into()),
                said("13")
            ],
            true
        ),
        13.0
    );
    // A synthetic notice does not end a turn.
    let notice = answer(
        Some(&t("30")),
        "n",
        "<synthetic>",
        None,
        serde_json::json!([]),
    );
    assert_eq!(
        secs(vec![ask(&t("00"), "go".into()), said("02"), notice], true),
        2.0
    );
    // A subagent's transcript adds no time of its own.
    assert_eq!(
        secs(vec![ask(&t("00"), "go".into()), said("05")], false),
        0.0
    );
}
