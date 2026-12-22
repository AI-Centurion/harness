use super::*;

#[test]
fn an_issue_holds_the_ticket_description_and_brief_then_a_link_to_the_ticket() {
    assert_eq!(
        ticket_text(7, " Dark mode. ", "## Files\n- a.ts\n"),
        "Dark mode.\n\n## Files\n- a.ts\n\n---\nHarness ticket [T7](https://harness.invalid/queue/7)\n"
    );
}

#[test]
fn a_ticket_without_a_description_starts_with_its_brief() {
    assert_eq!(
        ticket_text(3, "", "Plan"),
        "Plan\n\n---\nHarness ticket [T3](https://harness.invalid/queue/3)\n"
    );
}
