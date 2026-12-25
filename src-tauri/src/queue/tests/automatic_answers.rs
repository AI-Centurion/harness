//! The Automerge and Runs on answers Harness writes itself when the triager is sure of both.

use super::*;
use crate::sessions::Ask;
use serde_json::{json, Value};

fn text(t: &str) -> QueueItem {
    QueueItem { text: t.into(), ..Default::default() }
}

fn sure(location: &str, automerge: bool) -> Value {
    json!({ "location_automerge_sure": true, "worker_location": location, "github_blocker": "", "automerge": automerge })
}

fn scope_question() -> Ask {
    Ask { header: "Scope".into(), ..location_question(false, "") }
}

/// The text Harness saves for `item` and the questions left once both are settled, as `finish` does.
fn settled(item: QueueItem, brief: &Value, clarify: Vec<Ask>) -> (String, bool, Vec<Ask>) {
    let item = match answers_automatically(&item, brief) {
        Some(answers) => QueueItem { text: with_automatic_answers(&item.text, &answers), ..item },
        None => item,
    };
    let recommend = brief["automerge"].as_bool().unwrap_or(false);
    let (on, clarify) = settle_automerge(&item, recommend, "", clarify);
    let clarify = settle_worker_location(&item.text, brief, clarify);
    (item.text, on, clarify)
}

#[test]
fn any_sure_pair_is_written_and_asks_nothing() {
    for (location, automerge, word) in [("GitHub", true, "yes"), ("GitHub", false, "no"), ("Mac", true, "yes"), ("Mac", false, "no")] {
        let (saved, on, clarify) = settled(text("Fix it."), &sure(location, automerge), vec![]);
        assert_eq!(saved, format!("Fix it.\n\nAutomerge: {word}\n\nWorker location: {location}"));
        assert_eq!(on, automerge);
        assert!(clarify.is_empty());
    }
}

#[test]
fn other_questions_stay_without_automerge_and_runs_on() {
    let triager_asks = vec![scope_question(), automerge_question(true, ""), location_question(true, "")];
    let (_, on, clarify) = settled(text("Fix it."), &sure("Mac", true), triager_asks);
    assert!(on);
    assert_eq!(clarify, [scope_question()]);
}

#[test]
fn doubt_or_a_missing_answer_asks_both_questions() {
    let with = |key: &str, value: Value| {
        let mut b = sure("GitHub", true);
        b[key] = value;
        b
    };
    let asks_both = [automerge_question(true, ""), location_question(true, "")];
    for brief in [with("location_automerge_sure", json!(false)), with("location_automerge_sure", json!(null))] {
        assert_eq!(answers_automatically(&text("Fix it."), &brief), None);
        assert_eq!(settled(text("Fix it."), &brief, vec![]), ("Fix it.".into(), false, asks_both.to_vec()));
    }
    assert_eq!(answers_automatically(&text("Fix it."), &with("automerge", json!(null))), None);
    assert_eq!(answers_automatically(&text("Fix it."), &with("worker_location", json!(null))), None);
    assert_eq!(answers_automatically(&text("Fix it."), &with("worker_location", json!("Moon"))), None);
}

#[test]
fn the_users_own_lines_win() {
    let (saved, on, clarify) = settled(text("Fix it.\nAutomerge: no\nWorker location: Mac"), &sure("GitHub", true), vec![]);
    assert_eq!(saved, "Fix it.\nAutomerge: no\nWorker location: Mac");
    assert!(!on && clarify.is_empty());
    let (saved, on, _) = settled(text("Fix it.\nWorker location: GitHub"), &sure("Mac", false), vec![]);
    assert_eq!(saved, "Fix it.\nWorker location: GitHub\n\nAutomerge: no");
    assert!(!on);
}

#[test]
fn an_item_that_always_waits_for_review_gets_only_its_location() {
    let item = QueueItem { no_automerge: true, ..text("Fix it.") };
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
    // Recommending GitHub while naming what stops it is a contradiction: the user is asked about automerge.
    assert_eq!(answers_automatically(&text("Fix it."), &blocked("GitHub")), None);
    let (saved, _, clarify) = settled(text("Fix it."), &blocked("GitHub"), vec![]);
    assert_eq!(saved, "Fix it.");
    assert_eq!(clarify, [automerge_question(true, "")]);
}
