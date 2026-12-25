//! The Automerge and Runs on answers Harness writes itself when the triager names no doubt about them.

use super::*;
use crate::sessions::Ask;
use serde_json::{json, Value};

fn text(t: &str) -> QueueItem {
    QueueItem {
        text: t.into(),
        ..Default::default()
    }
}

fn sure(location: &str, automerge: bool) -> Value {
    json!({ "location_doubt": "", "automerge_doubt": "", "worker_location": location, "github_blocker": "", "automerge": automerge })
}

fn scope_question() -> Ask {
    Ask {
        header: "Scope".into(),
        ..location_question(false, "")
    }
}

/// The text Harness saves for `item` and the questions left once both are settled, as `finish` does.
fn settled(item: QueueItem, brief: &Value, clarify: Vec<Ask>) -> (String, bool, Vec<Ask>) {
    let item = QueueItem {
        text: with_automatic_answers(&item.text, &answers_automatically(&item, brief)),
        ..item
    };
    let recommend = brief["automerge"].as_bool().unwrap_or(false);
    let (on, clarify) = settle_automerge(&item, recommend, "", clarify);
    let clarify = settle_worker_location(&item.text, brief, clarify);
    (item.text, on, clarify)
}

#[test]
fn any_sure_pair_is_written_and_asks_nothing() {
    for (location, automerge, word) in [
        ("GitHub", true, "yes"),
        ("GitHub", false, "no"),
        ("Mac", true, "yes"),
        ("Mac", false, "no"),
    ] {
        let (saved, on, clarify) = settled(text("Fix it."), &sure(location, automerge), vec![]);
        assert_eq!(
            saved,
            format!("Fix it.\n\nAutomerge: {word}\n\nWorker location: {location}")
        );
        assert_eq!(on, automerge);
        assert!(clarify.is_empty());
    }
}

#[test]
fn other_questions_stay_without_automerge_and_runs_on() {
    let triager_asks = vec![
        scope_question(),
        automerge_question(true, ""),
        location_question(true, ""),
    ];
    let (_, on, clarify) = settled(text("Fix it."), &sure("Mac", true), triager_asks);
    assert!(on);
    assert_eq!(clarify, [scope_question()]);
}

fn with(key: &str, value: Value) -> Value {
    let mut brief = sure("GitHub", true);
    brief[key] = value;
    brief
}

#[test]
fn a_doubt_about_one_answer_asks_only_that_question() {
    let (saved, on, clarify) = settled(
        text("Fix it."),
        &with("location_doubt", json!("It may need the Mac's keychain.")),
        vec![],
    );
    assert_eq!(saved, "Fix it.\n\nAutomerge: yes");
    assert!(on);
    assert_eq!(clarify, [location_question(true, "")]);
    let (saved, _, clarify) = settled(
        text("Fix it."),
        &with("automerge_doubt", json!("It changes the release workflow.")),
        vec![],
    );
    assert_eq!(saved, "Fix it.\n\nWorker location: GitHub");
    assert_eq!(clarify, [automerge_question(true, "")]);
}

#[test]
fn doubts_about_both_ask_both_questions() {
    let mut brief = with("location_doubt", json!("It may need the Mac's keychain."));
    brief["automerge_doubt"] = json!("It changes the release workflow.");
    assert_eq!(
        answers_automatically(&text("Fix it."), &brief),
        AutomaticAnswers::default()
    );
    let asks_both = [automerge_question(true, ""), location_question(true, "")];
    assert_eq!(
        settled(text("Fix it."), &brief, vec![]),
        ("Fix it.".into(), false, asks_both.to_vec())
    );
}

#[test]
fn a_missing_field_counts_as_doubt() {
    let answers = |brief: Value| answers_automatically(&text("Fix it."), &brief);
    assert_eq!(
        answers(with("location_doubt", json!(null))),
        AutomaticAnswers {
            location: None,
            automerge: Some(true)
        }
    );
    assert_eq!(
        answers(with("automerge_doubt", json!(null))),
        AutomaticAnswers {
            location: Some("GitHub"),
            automerge: None
        }
    );
    assert_eq!(
        answers(with("automerge", json!(null))),
        AutomaticAnswers {
            location: Some("GitHub"),
            automerge: None
        }
    );
    assert_eq!(
        answers(with("worker_location", json!(null))),
        AutomaticAnswers {
            location: None,
            automerge: Some(true)
        }
    );
    assert_eq!(
        answers(with("worker_location", json!("Moon"))),
        AutomaticAnswers {
            location: None,
            automerge: Some(true)
        }
    );
}

#[test]
fn a_blank_doubt_counts_as_none() {
    let answers = answers_automatically(&text("Fix it."), &with("location_doubt", json!("  ")));
    assert_eq!(
        answers,
        AutomaticAnswers {
            location: Some("GitHub"),
            automerge: Some(true)
        }
    );
}

#[test]
fn the_users_own_lines_win() {
    let (saved, on, clarify) = settled(
        text("Fix it.\nAutomerge: no\nWorker location: Mac"),
        &sure("GitHub", true),
        vec![],
    );
    assert_eq!(saved, "Fix it.\nAutomerge: no\nWorker location: Mac");
    assert!(!on && clarify.is_empty());
    let (saved, on, _) = settled(
        text("Fix it.\nWorker location: GitHub"),
        &sure("Mac", false),
        vec![],
    );
    assert_eq!(saved, "Fix it.\nWorker location: GitHub\n\nAutomerge: no");
    assert!(!on);
}

#[test]
fn an_item_that_always_waits_for_review_gets_only_its_location() {
    let item = QueueItem {
        no_automerge: true,
        ..text("Fix it.")
    };
    let (saved, on, clarify) = settled(item, &sure("GitHub", true), vec![]);
    assert_eq!(saved, "Fix it.\n\nWorker location: GitHub");
    assert!(!on && clarify.is_empty());
}

#[test]
fn a_blocker_allows_only_the_mac() {
    let blocked = |location: &str| {
        let mut b = sure(location, true);
        b["github_blocker"] = json!("It needs Xcode.");
        b
    };
    let (saved, on, clarify) = settled(text("Fix it."), &blocked("Mac"), vec![]);
    assert_eq!(saved, "Fix it.\n\nAutomerge: yes\n\nWorker location: Mac");
    assert!(on && clarify.is_empty());
    // Recommending GitHub while naming what stops it writes no place; the blocker keeps the item off GitHub.
    let (saved, _, clarify) = settled(text("Fix it."), &blocked("GitHub"), vec![]);
    assert_eq!(saved, "Fix it.\n\nAutomerge: yes");
    assert!(clarify.is_empty());
}
