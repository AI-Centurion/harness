use super::*;

#[test]
fn only_an_at_claude_not_run_on_into_a_longer_word_asks_claude() {
    assert!(mentions_claude("@Claude what changed?"));
    assert!(mentions_claude("what changed, @claude?"));
    assert!(mentions_claude("ask @CLAUDE"));
    assert!(mentions_claude("@claudette @claude"));
    assert!(!mentions_claude("ask Claude"));
    assert!(!mentions_claude("@claudette"));
    assert!(!mentions_claude("@claude_bot"));
}

#[test]
fn each_whole_result_line_is_an_answer() {
    let out = concat!(
        r#"{"type":"assistant","message":{}}"#, "\n",
        r#"{"type":"result","result":"  It merged.  "}"#, "\n",
        r#"{"type":"result","subtype":"success","result":"You've hit your weekly limit","is_error":true}"#, "\n",
        r#"{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["API down"," timed out "]}"#, "\n",
        r#"{"type":"result","subtype":"error_max_turns","is_error":true,"errors":[]}"#, "\n",
        r#"{"type":"result","is_error":true}"#, "\n",
        r#"{"type":"result","result":" "}"#, "\n",
        "not json\n",
        r#"{"type":"result","result":"half"#,
    );
    let (texts, read) = answers(out.as_bytes());
    assert_eq!(
        texts,
        [
            "It merged.",
            "Claude hit an error: You've hit your weekly limit",
            "Claude hit an error: API down; timed out",
            "Claude hit an error: error_max_turns",
            "Claude hit an error with no details.",
            "I could not answer that.",
        ]
    );
    assert_eq!(&out[read..], r#"{"type":"result","result":"half"#);
    assert_eq!(answers(b"no line break"), (vec![], 0));
}

#[test]
fn claude_starts_with_no_settings_and_only_the_chat_tools() {
    let p = prompt("Will");
    assert!(p.contains("between Will and the people Will invited"));
    assert!(p.contains("list_chat_projects"));
    let c = command_line("/data/chat-mcp-3.json", "Will");
    assert!(c.starts_with("claude --setting-sources '' --strict-mcp-config --mcp-config '/data/chat-mcp-3.json' --tools '' "));
    assert!(c.contains("--allowedTools 'mcp__harness_chat__list_chat_projects,mcp__harness_chat__search_tickets,"));
    assert!(c.contains("mcp__harness_chat__set_view' --permission-mode dontAsk --disable-slash-commands"));
    assert!(c.contains("--append-system-prompt 'You are Claude in a chat between Will"));
}

#[test]
fn claude_restarts_when_not_running_or_when_another_account_has_usage_left() {
    let limited = |a: &str| a == "@main" || a == "Nick";
    assert!(restarts(false, "will-home", "will-home", limited));
    assert!(restarts(true, "@main", "will-home", limited));
    assert!(!restarts(true, "will-home", "@main", |_| false));
    assert!(!restarts(true, "@main", "Nick", limited));
    assert!(!restarts(true, "will-home", "will-home", limited));
}

#[test]
fn stopping_claude_when_none_runs_leaves_it_to_start_afresh() {
    STARTED.lock().unwrap().extend([7, 8]);
    stop_agent(7).unwrap();
    assert!(!STARTED.lock().unwrap().contains(&7));
    assert!(STARTED.lock().unwrap().contains(&8));
}

#[test]
fn each_chat_has_its_own_agent() {
    assert_eq!(name(4), "harness-chat-4");
    assert_eq!(handle(4), "json:harness-chat-4");
}
