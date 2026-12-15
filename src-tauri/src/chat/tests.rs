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

fn delivery(kind: &str, name: &str, text: &str) -> Delivery {
    Delivery {
        id: 1,
        kind: kind.into(),
        key: "s".into(),
        name: name.into(),
        link: None,
        by_name: "Daniel".into(),
        entries: 1,
        last_time: "2026-12-14T10:48:00Z".into(),
        text: text.into(),
        at: String::new(),
    }
}

#[test]
fn claude_reads_each_delivery_under_its_name_and_kind() {
    let text = delivered_text(&[delivery("log", "Queue jump", "User: hi"), delivery("brief", "Dark mode", "# Dark mode")]);
    assert_eq!(
        text,
        "## Queue jump (a conversation, delivered by Daniel, up to 2026-12-14T10:48:00Z)\n\nUser: hi\n\n\
         ## Dark mode (a queue item, delivered by Daniel, as it was at 2026-12-14T10:48:00Z)\n\n# Dark mode"
    );
    assert!(delivered_text(&[]).starts_with("Nothing has been delivered"));
}

#[test]
fn every_kind_of_pane_is_named_in_words() {
    let names: Vec<&str> = ["log", "assistant", "brief", "archived", "pr", "branch-diff", "file", "artifact", "metrics", "other"].map(kind_name).to_vec();
    assert_eq!(
        names,
        [
            "a conversation",
            "the assistant's conversation",
            "a queue item",
            "an archived queue item",
            "a pull request",
            "a file a branch changed",
            "a file",
            "an artifact",
            "a project's metrics",
            "a part of Harness"
        ]
    );
}

fn line(time: &str, text: &str) -> (String, String) {
    (time.into(), text.into())
}

#[test]
fn a_delivery_holds_the_lines_after_the_last_delivered() {
    let log = [line("10:00", "User: a"), line("10:01", "Claude: b"), line("10:02", "User: c")];
    assert_eq!(fresh(&log, None), Some(Fresh { text: "User: a\n\nClaude: b\n\nUser: c".into(), entries: 3, last_time: "10:02".into() }));
    assert_eq!(fresh(&log, Some("10:01")), Some(Fresh { text: "User: c".into(), entries: 1, last_time: "10:02".into() }));
    assert_eq!(fresh(&log, Some("10:02")), None);
    assert_eq!(fresh(&[], None), None);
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
fn claude_starts_with_no_settings_and_one_tool() {
    let p = prompt("Will");
    assert!(p.contains("between Will and the people Will invited"));
    assert!(p.contains("read_delivered"));
    let c = command_line("/data/chat-mcp.json", "Will");
    assert!(c.starts_with("claude --setting-sources '' --strict-mcp-config --mcp-config '/data/chat-mcp.json' --tools '' "));
    assert!(c.contains("--allowedTools 'mcp__harness_chat__read_delivered' --permission-mode dontAsk --disable-slash-commands"));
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
    *STARTED.lock().unwrap() = true;
    stop().unwrap();
    assert!(!*STARTED.lock().unwrap());
}
