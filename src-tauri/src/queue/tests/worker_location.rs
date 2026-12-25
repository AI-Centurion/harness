use super::*;
use serde_json::{json, Value};

fn text(t: &str) -> QueueItem {
    QueueItem {
        text: t.into(),
        ..Default::default()
    }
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
    assert!(!runs_on_github(
        "Worker location: GitHub\nWorker location: Mac"
    ));
    assert!(!runs_on_github("Fix it on GitHub."));
}

// src/util/workerLocation.test.ts checks the UI's copy of this rule with the same texts.
#[test]
fn a_new_location_replaces_the_last_line_or_is_added_at_the_end() {
    assert_eq!(
        with_worker_location(
            "Fix it.\n- **Worker location:** github.\nAutomerge: yes\n",
            "Mac"
        ),
        "Fix it.\nWorker location: Mac\nAutomerge: yes\n"
    );
    assert_eq!(
        with_worker_location("worker location: Mac\nWorker location: Mac", "GitHub"),
        "worker location: Mac\nWorker location: GitHub"
    );
    assert_eq!(
        with_worker_location("Fix it on GitHub: now.\n", "GitHub"),
        "Fix it on GitHub: now.\n\nWorker location: GitHub"
    );
    assert_eq!(
        with_worker_location("", "GitHub"),
        "Worker location: GitHub"
    );
}

#[test]
fn the_triager_is_asked_whenever_the_item_could_run_on_github() {
    let (rules, schema) = asked(&text("Fix it."), true);
    assert!(rules.contains("worker_location"));
    assert_eq!(
        schema["required"],
        json!([
            "github_blocker",
            "worker_location",
            "worker_location_reason",
            "location_doubt",
            "automerge_doubt"
        ])
    );
    assert_eq!(asked(&text("Fix it."), false).0, "");
    // The text names a place already: what stops it running on GitHub is still asked.
    assert_eq!(
        asked(&text("Fix it.\nWorker location: GitHub"), true),
        (rules, schema)
    );
    assert_eq!(
        asked(
            &QueueItem {
                merged_prs: vec![merged(1, "b1")],
                ..text("Fix it.")
            },
            true
        ),
        asked(&text("Fix it."), true)
    );
    assert_eq!(
        asked(
            &QueueItem {
                merged_prs: vec![merged(1, "b1"), merged(2, "b2")],
                ..text("Fix it.")
            },
            true
        )
        .0,
        ""
    );
}

#[test]
fn the_recommendation_becomes_the_first_option() {
    let clarify = settle_worker_location(
        "Fix it.",
        &json!({ "worker_location": "Mac", "worker_location_reason": "It needs the app." }),
        vec![],
    );
    assert_eq!(clarify, [location_question(false, "It needs the app.")]);
    assert_eq!(clarify[0].options[0].label, "This Mac (Recommended)");
    assert_eq!(settle_worker_location("Fix it.", &json!({}), clarify), []);
    // Chosen while it was triaged: nothing left to ask.
    assert_eq!(
        settle_worker_location(
            "Fix it.\nWorker location: GitHub",
            &json!({ "worker_location": "Mac" }),
            vec![]
        ),
        []
    );
}

#[test]
fn an_item_that_cannot_run_on_github_is_not_asked_about() {
    let brief = |blocker: &str| json!({ "worker_location": "Mac", "worker_location_reason": "", "github_blocker": blocker });
    assert_eq!(
        settle_worker_location(
            "Fix it.",
            &brief("It needs Xcode."),
            vec![location_question(true, "")]
        ),
        []
    );
    assert_eq!(
        settle_worker_location("Fix it.", &brief(" "), vec![]),
        [location_question(false, "")]
    );
}

#[test]
fn an_item_kept_off_github_runs_on_the_mac_even_after_a_worker_started() {
    let (c, p) = projects_db(&["A"]);
    let id = add_item(&c, &p[0], "queued");
    let text = || db::queue_item(&c, id).unwrap().text;
    db::set_queue_text(&c, id, "Fix it.").unwrap();
    keep_off_github(&c, id).unwrap();
    assert_eq!(text(), "Fix it.");
    db::start_work(&c, id, "%1", "s1", "b1", "").unwrap();
    db::set_queue_text(&c, id, "Fix it.\nWorker location: GitHub").unwrap();
    keep_off_github(&c, id).unwrap();
    assert_eq!(text(), "Fix it.\nWorker location: Mac");
}

#[test]
fn github_is_refused_with_the_triagers_reason() {
    assert_eq!(check_item_fits_github(&text("Fix it.")), Ok(()));
    let blocked = QueueItem {
        github_blocker: Some("It needs Xcode.".into()),
        ..text("Fix it.")
    };
    assert_eq!(
        check_item_fits_github(&blocked),
        Err("This task cannot run on GitHub: It needs Xcode.".into())
    );
}

#[test]
fn a_new_run_names_the_attachments_folder_whose_images_its_runner_is_sent() {
    let earlier = crate::agent::RemoteRun {
        id: "earlier".into(),
        ended: true,
        launch: json!({ "session": "s1" }),
        ..Default::default()
    };
    let run = new_run(earlier, std::path::Path::new("/data/attachments"));
    assert_eq!(
        run.launch,
        json!({ "session": "s1", "attachments": "/data/attachments" })
    );
    assert!(run.id != "earlier" && !run.ended);
}
