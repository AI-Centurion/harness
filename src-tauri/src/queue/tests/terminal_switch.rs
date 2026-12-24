//! What an agent stopped by a switch to or from a terminal is told, and which messages are sent on.

use super::*;

#[test]
fn an_agent_stopped_at_work_is_cut_off() {
    let ended = || TurnState { ended: true, ..Default::default() };
    assert!(is_cut_off(&TurnState::default()), "mid-turn");
    assert!(is_cut_off(&TurnState { awaits_checks: true, ..Default::default() }), "mid-turn, fixing a failed check");
    assert!(is_cut_off(&TurnState { background_command: true, ..ended() }), "its background command still runs");
}

#[test]
fn an_agent_that_finished_or_waits_is_not_cut_off() {
    let ended = || TurnState { ended: true, ..Default::default() };
    assert!(!is_cut_off(&ended()), "finished");
    assert!(!is_cut_off(&TurnState { asking: true, ..Default::default() }), "waiting for the user mid-turn");
    assert!(!is_cut_off(&TurnState { background_command: true, awaits_checks: true, ..ended() }), "waiting for its checks");
    assert!(!is_cut_off(&TurnState { reported: true, ..Default::default() }), "its report is written");
}

#[test]
fn an_agent_moved_to_another_account_goes_on_when_its_work_was_cut_off() {
    let ended = || TurnState { ended: true, ..Default::default() };
    let failed = true;
    assert!(goes_on_after_move(&TurnState::default(), !failed), "mid-turn");
    assert!(goes_on_after_move(&ended(), failed), "stopped at the usage limit");
    assert!(goes_on_after_move(&TurnState { asking: true, ..ended() }, failed), "a terminal shows the limit's own dialog");
    assert!(!goes_on_after_move(&ended(), !failed), "finished");
    assert!(!goes_on_after_move(&TurnState { asking: true, ..ended() }, !failed), "its answer ends in a question");
    assert!(!goes_on_after_move(&TurnState { reported: true, ..Default::default() }, !failed), "reported, still in its turn");
    assert!(!goes_on_after_move(&TurnState { reported: true, ..ended() }, failed), "its report is written");
}

#[test]
fn an_agent_keeps_its_account_while_its_open_question_waits() {
    let asking = |ended| TurnState { asking: true, ended, ..Default::default() };
    assert!(waits_on_open_question(&asking(false), false));
    assert!(!waits_on_open_question(&asking(true), false), "a question written as text is in the transcript");
    assert!(!waits_on_open_question(&asking(false), true), "a failed turn asks nothing");
    assert!(!waits_on_open_question(&TurnState::default(), false), "mid-turn, asking nothing");
}

#[test]
fn unread_messages_wait_in_order_as_whoever_wrote_them() {
    let c = db::open(":memory:").unwrap();
    let texts = ["first", "🐴 The checks passed.", "/Users/will/shot.png", "last"].map(String::from);
    leave_messages(&c, 7, &texts).unwrap();
    let left: Vec<_> = db::pending_messages(&c).unwrap().into_iter().map(|m| (m.item_id, m.text, m.harness)).collect();
    let expected = [("first", false), ("The checks passed.", true), ("/Users/will/shot.png", false), ("last", false)];
    assert_eq!(left, expected.map(|(text, harness)| (7, text.to_string(), harness)));
}

#[test]
fn restart_notes_and_slash_commands_are_not_sent_on() {
    let c = db::open(":memory:").unwrap();
    let texts = [MOVED_TO_TERMINAL, MOVED_FROM_TERMINAL, CUT_OFF, "/model opus", "/exit", ""].map(String::from);
    leave_messages(&c, 7, &texts).unwrap();
    assert!(db::pending_messages(&c).unwrap().is_empty());
}

#[test]
fn the_first_message_is_not_taken_for_a_folder_the_agent_may_use() {
    assert_eq!(add_first_message("claude --resume s --add-dir '/wt-1'", "Go on."), format!("claude --resume s --add-dir '/wt-1' -- '{}Go on.'", tmux::HORSE));
}

/// A fresh folder `name` for one test's transcript and usage records, and the agents' folder, shared by the tests
/// because the app sets it once.
fn folders(name: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("harness-terminal-switch-{}", std::process::id()));
    crate::agent::init(&root);
    let agent = root.join("agents").join(name);
    let records = root.join("records").join(name);
    for dir in [&agent, &records] {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
    }
    (agent, records)
}

fn write_lines(path: PathBuf, lines: &[Value]) {
    std::fs::write(path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
}

fn prompt(text: &str) -> Value {
    json!({"type": "user", "timestamp": "2026-01-01T00:00:05.000Z", "message": {"content": text}})
}

#[test]
fn the_outbox_tells_a_turns_end_without_a_terminal_and_the_transcript_in_one() {
    let (agent, records) = folders("switch-turn");
    let ended = |pane: &str| has_turn_ended(pane, &records, &records, "s");
    write_lines(agent.join("outbox.jsonl"), &[json!({"type": "result"})]);
    write_lines(records.join("s.jsonl"), &[prompt("go")]);
    assert!(ended("json:switch-turn"));
    assert!(!ended("%3"), "the outbox is older than the terminal");
    write_lines(agent.join("outbox.jsonl"), &[json!({"type": "assistant"})]);
    write_lines(records.join("s.jsonl"), &[prompt("go"), prompt("[Request interrupted by user]")]);
    assert!(!ended("json:switch-turn"));
    assert!(ended("%3"));
}

#[test]
fn an_unread_message_is_left_once_when_the_agent_moves_to_a_terminal() {
    let (agent, records) = folders("switch-unread");
    let sent = |text: &str| json!({"type": "user", "message": {"role": "user", "content": [{"type": "text", "text": text}]}});
    write_lines(agent.join("inbox.jsonl"), &[sent("The brief"), sent("Why is this stalled?")]);
    write_lines(records.join("s.jsonl"), &[prompt("The brief")]);
    let unread = || -> Vec<String> { find_unread("json:switch-unread", &records.join("s.jsonl"), 0.0).unwrap().into_iter().map(|m| m.text).collect() };
    assert_eq!(unread(), ["Why is this stalled?"]);
    crate::agent::remove_inbox("json:switch-unread").unwrap();
    assert!(unread().is_empty(), "a second try after a failed switch");
}

#[test]
fn an_unread_message_is_left_once_when_the_agent_moves_back() {
    let (_, records) = folders("switch-back-unread");
    let queued = json!({"type": "queue-operation", "operation": "enqueue", "timestamp": "2026-01-01T00:00:05.000Z", "content": "Add a test too"});
    write_lines(records.join("s.jsonl"), &[prompt("go"), queued]);
    let unread = |since: f64| -> Vec<String> { find_unread("%3", &records.join("s.jsonl"), since).unwrap().into_iter().map(|m| m.text).collect() };
    assert_eq!(unread(0.0), ["Add a test too"]);
    // 2 January 2026, when a later terminal started.
    assert!(unread(1_767_312_000.0).is_empty());
}
