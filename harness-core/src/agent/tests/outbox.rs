//! Reading an agent's outbox: turns, permission requests, questions and partial lines.

use super::*;

#[test]
fn a_normal_turn_has_no_requests_and_reads_to_the_end() {
    let bytes = lines(&[INIT, ASSISTANT, RESULT]);
    let out = read(&bytes, 0, &HashSet::new());
    assert!(out.requests.is_empty());
    assert_eq!(out.offset, bytes.len() as u64);
    assert_eq!(out.messages.len(), 3);
    assert!(matches!(&out.messages[2], Message::Known(m) if m.as_result().is_some()));
}

#[test]
fn a_permission_request_stays_open_and_holds_the_offset() {
    let bytes = lines(&[INIT, ASSISTANT, PERMISSION]);
    let out = read(&bytes, 10, &HashSet::new());
    assert_eq!(
        out.requests,
        vec![Request {
            id: "r1".into(),
            tool: "Bash".into(),
            input: json!({"command": "rm -rf build"})
        }]
    );
    assert_eq!(out.offset, 10 + lines(&[INIT, ASSISTANT]).len() as u64);
    // Answered: the next read moves past it.
    let out = read(&bytes, 10, &HashSet::from(["r1".to_string()]));
    assert!(out.requests.is_empty());
    assert_eq!(out.offset, 10 + bytes.len() as u64);
}

#[test]
fn a_withdrawn_request_is_not_open() {
    let bytes = lines(&[
        PERMISSION,
        r#"{"type":"control_cancel_request","request_id":"r1"}"#,
    ]);
    assert!(read(&bytes, 0, &HashSet::new()).requests.is_empty());
}

#[test]
fn a_permission_is_allowed_as_asked_or_denied() {
    let r = read(&lines(&[PERMISSION]), 0, &HashSet::new())
        .requests
        .remove(0);
    let yes =
        serde_json::to_value(answer_input(&r, &[answer(&[1], None, false)]).unwrap()).unwrap();
    assert_eq!(yes["type"], "control_response");
    assert_eq!(yes["response"]["subtype"], "success");
    assert_eq!(yes["response"]["request_id"], "r1");
    assert_eq!(
        yes["response"]["response"],
        json!({"behavior": "allow", "updatedInput": {"command": "rm -rf build"}})
    );
    let no = serde_json::to_value(answer_input(&r, &[answer(&[2], None, false)]).unwrap()).unwrap();
    assert_eq!(no["response"]["response"]["behavior"], "deny");
    let asked = asked(&r);
    assert!(asked.screen);
    assert_eq!(
        asked.questions[0].question,
        "Claude wants to use Bash: rm -rf build"
    );
}

#[test]
fn a_question_is_answered_by_question_text_keeping_the_questions() {
    let r = read(&lines(&[ASSISTANT, QUESTION]), 0, &HashSet::new())
        .requests
        .remove(0);
    assert_eq!(asked(&r).questions.len(), 2);
    assert!(!asked(&r).screen);
    let v = serde_json::to_value(
        answer_input(
            &r,
            &[
                answer(&[3], Some("Green"), false),
                answer(&[1, 3], None, true),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    let input = &v["response"]["response"]["updatedInput"];
    assert_eq!(v["response"]["response"]["behavior"], "allow");
    assert_eq!(
        input["answers"],
        json!({"Which colour?": "Green", "Which sizes?": "S, L"})
    );
    assert_eq!(input["questions"], r.input["questions"]);
    assert!(answer_input(&r, &[answer(&[1], None, false)]).is_err());
}

#[test]
fn the_page_shows_the_oldest_of_two_questions_asked_at_once() {
    // Claude can make two AskUserQuestion calls in one turn; the transcript shows the newest, but `answer` answers
    // the oldest, so the newest's answers were refused as one per question of the wrong request.
    let second = r#"{"type":"control_request","request_id":"r3","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which shape?","header":"Shape","options":[{"label":"Round","description":""}],"multiSelect":false}]},"permission_suggestions":[],"tool_use_id":"toolu_3"}}"#;
    let agent = data().join("agents/two-questions");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(
        agent.join("outbox.jsonl"),
        lines(&[ASSISTANT, QUESTION, ASSISTANT, second]),
    )
    .unwrap();
    let c = crate::db::open(":memory:").unwrap();
    let shown = waiting(&c, "json:two-questions").unwrap().unwrap();
    assert_eq!(
        shown
            .questions
            .iter()
            .map(|q| q.question.as_str())
            .collect::<Vec<_>>(),
        ["Which colour?", "Which sizes?"]
    );
    let oldest = pending(&c, "json:two-questions").unwrap().remove(0);
    assert!(answer_input(&oldest, &[answer(&[1], None, false)]).is_err());
    assert!(answer_input(
        &oldest,
        &[answer(&[1], None, false), answer(&[2], None, true)]
    )
    .is_ok());
    crate::db::agent_answered(&c, "json:two-questions", "r2").unwrap();
    assert_eq!(
        waiting(&c, "json:two-questions")
            .unwrap()
            .unwrap()
            .questions[0]
            .question,
        "Which shape?"
    );
    crate::db::agent_answered(&c, "json:two-questions", "r3").unwrap();
    assert!(waiting(&c, "json:two-questions").unwrap().is_none());
}

#[test]
fn a_turn_nobody_asked_for_reads_like_any_other() {
    // A background task finishing starts a turn of its own: a second result with no message from Harness.
    let bytes = lines(&[INIT, ASSISTANT, RESULT, NOTIFICATION, ASSISTANT, RESULT]);
    let out = read(&bytes, 0, &HashSet::new());
    assert!(out.requests.is_empty());
    assert_eq!(out.offset, bytes.len() as u64);
    assert_eq!(
        out.messages
            .iter()
            .filter(|m| matches!(m, Message::Known(m) if m.as_result().is_some()))
            .count(),
        2
    );
}

#[test]
fn an_unknown_type_is_kept_raw() {
    let out = read(
        &lines(&[r#"{"type":"brand_new","x":1}"#, RESULT]),
        0,
        &HashSet::new(),
    );
    assert!(
        matches!(&out.messages[0], Message::Unknown(v) if *v == json!({"type": "brand_new", "x": 1}))
    );
    assert!(matches!(&out.messages[1], Message::Known(_)));
}

#[test]
fn a_partial_last_line_waits_for_the_next_read() {
    let mut bytes = lines(&[INIT]);
    let whole = bytes.len() as u64;
    bytes.extend_from_slice(&PERMISSION.as_bytes()[..30]);
    let out = read(&bytes, 0, &HashSet::new());
    assert_eq!(out.offset, whole);
    assert!(out.requests.is_empty());
    assert_eq!(out.messages.len(), 1);
}
