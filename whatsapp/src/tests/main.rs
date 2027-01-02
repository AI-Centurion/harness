use crate::unreadable_command_answer;

fn error_of(line: &str) -> serde_json::Error {
    serde_json::from_str::<crate::protocol::Command>(line).unwrap_err()
}

#[test]
fn an_unreadable_command_with_a_request_number_is_answered() {
    let line = r#"{"request":5,"type":7}"#;
    let answer = unreadable_command_answer(line, &error_of(line)).unwrap();
    assert_eq!((answer.kind, answer.request), ("answer", 5));
    assert!(answer.error.starts_with("unreadable command"));
}

#[test]
fn an_unreadable_command_without_one_is_not() {
    assert!(unreadable_command_answer("not json", &error_of("not json")).is_none());
}
