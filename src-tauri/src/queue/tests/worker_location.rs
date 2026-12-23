use super::*;
use serde_json::{json, Value};

fn text(t: &str) -> QueueItem {
    QueueItem { text: t.into(), ..Default::default() }
}

fn asked(item: &QueueItem, github_is_set_up: bool) -> (String, Value) {
    let (mut rules, mut schema) = (String::new(), json!({ "properties": {}, "required": [] }));
    ask_triager_for_location(item, github_is_set_up, &mut rules, &mut schema);
    (rules, schema)
}

#[test]
fn the_last_worker_location_line_decides() {
    assert!(runs_on_github("Fix it.\nWorker location: GitHub"));
    assert!(runs_on_github("- **Worker location:** github."));
    assert!(!runs_on_github("Worker location: GitHub\nWorker location: Mac"));
    assert!(!runs_on_github("Fix it on GitHub."));
}

// src/util/workerLocation.test.ts checks the UI's copy of this rule with the same texts.
#[test]
fn a_new_location_replaces_the_last_line_or_is_added_at_the_end() {
    assert_eq!(with_worker_location("Fix it.\n- **Worker location:** github.\nAutomerge: yes\n", "Mac"), "Fix it.\nWorker location: Mac\nAutomerge: yes\n");
    assert_eq!(with_worker_location("worker location: Mac\nWorker location: Mac", "GitHub"), "worker location: Mac\nWorker location: GitHub");
    assert_eq!(with_worker_location("Fix it on GitHub: now.\n", "GitHub"), "Fix it on GitHub: now.\n\nWorker location: GitHub");
    assert_eq!(with_worker_location("", "GitHub"), "Worker location: GitHub");
}

#[test]
fn the_triager_is_asked_only_when_there_is_a_choice() {
    let (rules, schema) = asked(&text("Fix it."), true);
    assert!(rules.contains("worker_location"));
    assert_eq!(schema["required"], json!(["worker_location", "worker_location_reason"]));
    assert_eq!(asked(&text("Fix it."), false).0, "");
    assert_eq!(asked(&text("Fix it.\nWorker location: Mac"), true).0, "");
}

#[test]
fn the_recommendation_becomes_the_first_option() {
    let clarify = settle_worker_location("Fix it.", &json!({ "worker_location": "Mac", "worker_location_reason": "It needs the app." }), vec![]);
    assert_eq!(clarify, [location_question(false, "It needs the app.")]);
    assert_eq!(clarify[0].options[0].label, "This Mac (Recommended)");
    assert_eq!(settle_worker_location("Fix it.", &json!({}), clarify), []);
    // Chosen while it was triaged: nothing left to ask.
    assert_eq!(settle_worker_location("Fix it.\nWorker location: GitHub", &json!({ "worker_location": "Mac" }), vec![]), []);
}
