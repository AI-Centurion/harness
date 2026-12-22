use super::*;

fn issue(body: &str) -> Issue {
    Issue {
        title: "Sidebar overflows".into(),
        url: format!("https://github.com/{HARNESS_REPO}/issues/7"),
        body: body.into(),
    }
}

#[test]
fn the_task_links_the_issue_and_holds_its_body() {
    let text = issue("It scrolls sideways.").task_text(7);
    assert_eq!(text, format!("Fix [#7](https://github.com/{HARNESS_REPO}/issues/7): Sidebar overflows\n\nIt scrolls sideways."));
}

#[test]
fn a_long_body_is_cut_to_the_task_limit_on_a_character_boundary() {
    let text = issue(&"é".repeat(MAX_TEXT)).task_text(7);
    assert!(text.len() <= MAX_TEXT);
    assert!(text.ends_with('é'));
}

#[test]
fn the_issue_number_must_be_positive() {
    assert_eq!(issue_number(&json!({ "issue": 7 })), Ok(7));
    assert!(issue_number(&json!({ "issue": 0 })).is_err());
    assert!(issue_number(&json!({})).is_err());
}
