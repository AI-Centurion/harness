use super::*;

const START: &str = "2026-01-01T00:00:00.000Z";
const LATER: &str = "2026-01-01T00:00:05.000Z";

fn user(at: &str, content: Value) -> Value {
    serde_json::json!({"type": "user", "timestamp": at, "message": {"content": content}})
}

fn mid_turn(prompt: Value) -> Value {
    serde_json::json!({"type": "attachment", "timestamp": LATER, "attachment": {"type": "queued_command", "prompt": prompt}})
}

fn queue(operation: &str, reason: Option<&str>, content: &str) -> Value {
    serde_json::json!({"type": "queue-operation", "timestamp": LATER, "operation": operation, "reason": reason, "content": content})
}

fn unread(name: &str, records: &[Value], sent: &[&str]) -> Vec<usize> {
    unread_messages(&transcript(name, records), unix_secs(START).unwrap(), sent)
}

fn unread_typed(name: &str, records: &[Value]) -> Vec<String> {
    unread_typed_messages(&transcript(name, records), unix_secs(START).unwrap())
}

#[test]
fn a_message_the_transcript_took_in_is_read_and_any_other_is_not() {
    let records = [user(LATER, "The brief".into()), result("u", "t1"), mid_turn(text("And the tests"))];
    assert_eq!(unread("unread-some", &records, &["The brief", "And the tests\n", "Why is this stalled?"]), [2]);
    assert_eq!(unread("unread-all", &[], &["a", "b"]), [0, 1]);
}

#[test]
fn messages_that_started_one_turn_together_are_all_read() {
    let together = serde_json::json!([{"type": "text", "text": "The brief\n"}, {"type": "text", "text": "And the tests"}]);
    assert_eq!(unread("unread-together", &[user(LATER, together)], &["The brief", "And the tests", "More"]), [2]);
}

#[test]
fn a_prompt_accounts_for_one_message_and_only_since_the_start() {
    let before = user("2025-12-31T23:00:00.000Z", "yes".into());
    assert_eq!(unread("unread-twice", &[before.clone(), user(LATER, "yes".into())], &["yes", "yes"]), [1]);
    assert_eq!(unread("unread-before", &[before], &["yes"]), [0]);
}

#[test]
fn an_image_alone_is_read_once_a_prompt_holds_an_image() {
    let image = serde_json::json!([{"type": "image", "source": {}}]);
    assert_eq!(unread("unread-image", &[result("u", "t1")], &[""]), [0]);
    assert!(unread("read-image", &[user(LATER, image)], &[""]).is_empty());
    let captioned = serde_json::json!([{"type": "image", "source": {}}, {"type": "text", "text": "This one"}]);
    assert_eq!(unread("read-captioned-image", &[user(LATER, captioned)], &["", "This one"]), [0], "an image with text is that text");
}

#[test]
fn a_typed_message_still_waiting_is_unread() {
    let records = [
        queue("enqueue", None, "one"),
        queue("enqueue", None, "two"),
        queue("enqueue", None, "three"),
        queue("enqueue", None, "<task-notification>\n<task-id>b1</task-id>"),
        queue("remove", Some("absorbed_mid_turn"), "one"),
        mid_turn("one".into()),
    ];
    assert_eq!(unread_typed("typed", &records), ["two", "three"]);
}

#[test]
fn a_typed_message_taken_back_or_run_as_a_command_is_not_unread() {
    let records = [
        queue("enqueue", None, "never mind"),
        queue("remove", None, "never mind"),
        queue("enqueue", None, "du -h"),
        user(LATER, "<bash-input>du -h</bash-input>".into()),
        queue("enqueue", None, "<pasted_content id=\"a\">\nhello\n</pasted_content id=\"a\">"),
    ];
    assert_eq!(unread_typed("typed-back", &records), ["hello"]);
}

#[test]
fn a_transcript_ends_mid_turn_however_long_it_has_been_quiet() {
    let dir = fresh_dir("ends-mid-turn");
    let path = dir.join("s.jsonl");
    let ends = |records: &[Value]| {
        write_jsonl(&path, records);
        set_age(&path, Duration::from_secs(60 * 60));
        ends_mid_turn(&path)
    };
    assert!(ends(&[user(LATER, "go".into())]));
    assert!(ends(&[reply("m", "tool_use".into(), text("Running it."))]));
    assert!(!ends(&[reply("m", "end_turn".into(), text("Done."))]));
    assert!(!ends(&[user(LATER, "[Request interrupted by user]".into())]));
    let filler = || reply("<synthetic>", "stop_sequence".into(), text("No response requested."));
    assert!(ends(&[reply("m", "tool_use".into(), text("Running it.")), filler()]), "Claude Code's filler ends no turn");
    assert!(!ends(&[reply("m", "end_turn".into(), text("Done.")), filler()]));
    assert!(!ends(&[user(LATER, "go".into()), reply("<synthetic>", "stop_sequence".into(), text("You've hit your limit"))]));
    assert!(!ends_mid_turn(&dir.join("none.jsonl")));
}
