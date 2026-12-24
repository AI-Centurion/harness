//! The Automerge and Runs on answers Harness writes itself when the triager is very sure.

use super::*;
use serde_json::json;

fn text(t: &str) -> QueueItem {
    QueueItem { text: t.into(), ..Default::default() }
}

fn sure() -> serde_json::Value {
    json!({ "github_automerge_sure": true, "worker_location": "GitHub", "github_blocker": "", "automerge": true })
}

#[test]
fn a_sure_triager_answers_both_questions() {
    assert!(answers_automatically(&text("Fix it."), &sure()));
    // The user's own GitHub or yes answers agree with it.
    assert!(answers_automatically(&text("Fix it.\nAutomerge: yes\nWorker location: GitHub"), &sure()));
}

#[test]
fn any_doubt_or_contrary_answer_leaves_the_questions_to_the_user() {
    let with = |key: &str, value: serde_json::Value| {
        let mut b = sure();
        b[key] = value;
        b
    };
    assert!(!answers_automatically(&text("Fix it."), &with("github_automerge_sure", json!(false))));
    assert!(!answers_automatically(&text("Fix it."), &with("github_automerge_sure", json!(null))));
    assert!(!answers_automatically(&text("Fix it."), &with("worker_location", json!("Mac"))));
    assert!(!answers_automatically(&text("Fix it."), &with("github_blocker", json!("It needs Xcode."))));
    assert!(!answers_automatically(&text("Fix it."), &with("automerge", json!(false))));
    assert!(!answers_automatically(&QueueItem { no_automerge: true, ..text("Fix it.") }, &sure()));
    assert!(!answers_automatically(&text("Fix it.\nAutomerge: no"), &sure()));
    assert!(!answers_automatically(&text("Fix it.\nWorker location: Mac"), &sure()));
}

#[test]
fn the_answers_are_added_only_where_the_text_has_none() {
    assert_eq!(with_automatic_answers("Fix it.\n"), "Fix it.\n\nAutomerge: yes\n\nWorker location: GitHub");
    assert_eq!(with_automatic_answers("Fix it.\nWorker location: Mac"), "Fix it.\nWorker location: Mac\n\nAutomerge: yes");
    let answered = "Fix it.\nAutomerge: yes\nWorker location: GitHub";
    assert_eq!(with_automatic_answers(answered), answered);
}

#[test]
fn answered_text_leaves_only_the_triagers_other_questions() {
    let item = text(&with_automatic_answers("Fix it."));
    let other = location_question(false, "");
    let other = crate::sessions::Ask { header: "Scope".into(), ..other };
    let (on, clarify) = settle_automerge(&item, false, "", vec![other.clone()]);
    assert!(on);
    assert_eq!(settle_worker_location(&item.text, &sure(), clarify), [other]);
    let (on, clarify) = settle_automerge(&item, false, "", vec![]);
    assert!(on && settle_worker_location(&item.text, &sure(), clarify).is_empty());
}
