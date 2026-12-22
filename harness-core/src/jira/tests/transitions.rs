use super::*;

const TO_DO: &str = r#"{"fields":{"status":{"name":"To Do","statusCategory":{"key":"new"}}}}"#;

#[test]
fn an_issue_moves_to_the_status_named_done() {
    let offered = r#"{"transitions":[
        {"id":"1","to":{"name":"In Progress","statusCategory":{"key":"indeterminate"}}},
        {"id":"2","to":{"name":"Won't do","statusCategory":{"key":"done"}}},
        {"id":"3","to":{"name":"Done","statusCategory":{"key":"done"}}}]}"#;
    let log = fake_curl(&[(200, TO_DO), (200, offered), (204, "")]);
    assert_eq!(mark_done(&login(), "ABC-1"), Ok(()));
    assert!(std::fs::read_to_string(log)
        .unwrap()
        .contains(r#"data-raw = "{\"transition\":{\"id\":\"3\"}}""#));
}

#[test]
fn an_issue_already_done_is_left() {
    fake_curl(&[(
        200,
        r#"{"fields":{"status":{"name":"Closed","statusCategory":{"key":"done"}}}}"#,
    )]);
    assert_eq!(mark_done(&login(), "ABC-1"), Ok(()));
}

#[test]
fn no_way_to_a_done_status_is_an_error() {
    fake_curl(&[(200, TO_DO), (200, r#"{"transitions":[]}"#)]);
    assert_eq!(
        mark_done(&login(), "ABC-1"),
        Err("Jira offers no change from the status “To Do” to a done status.".into())
    );
}

#[test]
fn jiras_reason_for_refusing_is_given() {
    let offered =
        r#"{"transitions":[{"id":"3","to":{"name":"Closed","statusCategory":{"key":"done"}}}]}"#;
    fake_curl(&[
        (200, TO_DO),
        (200, offered),
        (
            400,
            r#"{"errorMessages":[],"errors":{"resolution":"Resolution is required."}}"#,
        ),
    ]);
    assert_eq!(
        mark_done(&login(), "ABC-1"),
        Err("Jira answered: Resolution is required.".into())
    );
}
