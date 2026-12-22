//! The Automerge question a triaged item asks, and the answer read back from its text.

use super::*;
use crate::sessions::Ask;

#[test]
fn the_answer_is_the_last_automerge_line_of_the_text() {
    assert_eq!(automerge_answer("Fix it.\n\nAutomerge: yes"), Some(true));
    assert_eq!(
        automerge_answer("Fix it.\n**Automerge:** Wait for review."),
        Some(false)
    );
    assert_eq!(
        automerge_answer("Automerge: no\n- automerge: on"),
        Some(true)
    );
    assert_eq!(automerge_answer("Automerge: maybe"), None);
    assert_eq!(automerge_answer("Turn on automerge for the flame"), None);
}

#[test]
fn the_recommended_option_comes_first_with_the_triagers_reason() {
    let on = automerge_question(true, "A pure function with tests.");
    assert_eq!(on.header, AUTOMERGE);
    let labels = |a: &Ask| {
        a.options
            .iter()
            .map(|o| o.label.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(&on), ["Automerge (Recommended)", "Wait for review"]);
    assert_eq!(on.options[0].description, "A pure function with tests.");
    let off = automerge_question(false, "");
    assert_eq!(labels(&off), ["Wait for review (Recommended)", "Automerge"]);
    assert!(!off.options[0].description.is_empty());
}

#[test]
fn an_unanswered_item_asks_once_and_an_answered_one_takes_the_answer() {
    let asked = |c: &[Ask]| c.iter().filter(|a| a.header == AUTOMERGE).count();
    let text = |text: &str| QueueItem {
        text: text.into(),
        ..item(1, "p", "triaging")
    };
    // No answer yet: the question is added, and automerge waits for it.
    let (on, clarify) = settle_automerge(&text("Fix it."), true, "", vec![]);
    assert_eq!((on, asked(&clarify)), (false, 1));
    // The triager asked it too, before another question: Harness's own is asked instead, last.
    let other = Ask {
        header: "Archive list".into(),
        ..automerge_question(true, "")
    };
    let (_, again) = settle_automerge(
        &text("Fix it."),
        true,
        "",
        vec![automerge_question(false, ""), other.clone()],
    );
    assert_eq!(again, [other, automerge_question(true, "")]);
    // Answered: the answer stands over the triager's, and the question goes.
    let (on, clarify) = settle_automerge(&text("Fix it.\nAutomerge: yes"), false, "", clarify);
    assert_eq!((on, asked(&clarify)), (true, 0));
    // An item whose pull requests always wait asks nothing and stays off.
    assert_eq!(
        settle_automerge(
            &QueueItem {
                no_automerge: true,
                ..text("Fix it.")
            },
            true,
            "",
            vec![]
        ),
        (false, vec![])
    );
}
