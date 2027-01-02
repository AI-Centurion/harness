//! Starting and stopping (HARNESS-EXCHANGE.md sections 1, 2, 3 and 7): the Go helper's session, no session, a new
//! link, unreadable and unknown commands, and unlinking.

use std::sync::Arc;

use serde_json::json;

use super::harness_side::{RunningHelper, TestFolder, linked_helper};
use super::sign_in_tests::actions_sent;
use super::stand_in::StandInGoogle;
use crate::client::FILES_FOLDER;
use crate::session::SESSION_FILE;
use crate::start::SIGN_IN_AGAIN;

#[test]
fn the_go_helpers_session_and_files_are_deleted_and_harness_asked_to_sign_in_again() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    std::fs::create_dir_all(folder.0.join("media")).unwrap();
    for name in [
        "session.db",
        "session.db-wal",
        "session.db-shm",
        "media/photo.jpg",
    ] {
        std::fs::write(folder.0.join(name), b"made-up").unwrap();
    }
    let helper = RunningHelper::start(&google, &folder, false);
    assert_eq!(helper.wait_for_state("unlinked")["error"], SIGN_IN_AGAIN);
    helper.wait_until_finished().unwrap();
    for name in ["session.db", "session.db-wal", "session.db-shm", "media"] {
        assert!(!folder.0.join(name).exists(), "{name} is left");
    }
    assert!(
        google.all_requests().is_empty(),
        "nothing was sent to Google"
    );
}

#[test]
fn no_saved_session_asks_to_sign_in_again() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let helper = RunningHelper::start(&google, &folder, false);
    assert_eq!(helper.wait_for_state("unlinked")["error"], SIGN_IN_AGAIN);
    helper.wait_until_finished().unwrap();
}

#[test]
fn an_unreadable_session_is_deleted() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.0.join(SESSION_FILE), b"{not json").unwrap();
    let helper = RunningHelper::start(&google, &folder, false);
    assert!(
        helper.wait_for_state("unlinked")["error"]
            .as_str()
            .unwrap()
            .contains("Sign in again")
    );
    helper.wait_until_finished().unwrap();
    assert!(!folder.0.join(SESSION_FILE).exists());
}

#[test]
fn linking_again_starts_from_nothing_and_waits_for_sign_in() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    std::fs::create_dir_all(folder.0.join(FILES_FOLDER)).unwrap();
    std::fs::write(folder.0.join(SESSION_FILE), b"{}").unwrap();
    std::fs::write(folder.0.join(FILES_FOLDER).join("old"), b"made-up").unwrap();
    let mut helper = RunningHelper::start(&google, &folder, true);
    helper.ask(json!({"type": "dance"}));
    assert!(
        !helper.events().iter().any(|e| e["type"] == "state"),
        "nothing is said before sign_in"
    );
    assert!(!folder.0.join(SESSION_FILE).exists());
    assert!(!folder.0.join(FILES_FOLDER).exists());
    assert!(google.all_requests().is_empty());
    helper.stop().unwrap();
}

#[test]
fn unreadable_and_unknown_commands_are_answered_with_an_error() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    helper.write_line(r#"{"request": 41, "type": 5}"#);
    helper.write_line("not json at all");
    let unreadable = helper.wait_for("the answer to 41", |e| e["request"] == 41);
    assert!(!unreadable["error"].as_str().unwrap().is_empty());
    assert_eq!(
        helper.ask(json!({"type": "dance"}))["error"],
        "unknown command \"dance\""
    );
    assert_eq!(
        helper.ask(json!({"type": "send", "conversation": "conversation:c", "text": "x"}))["error"],
        "No Google Messages account is linked."
    );
    helper.stop().unwrap();
}

#[test]
fn unlinking_unpairs_on_the_phone_deletes_everything_and_ends() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let mut helper = linked_helper(&google, &folder);
    let answer = helper.ask(json!({"type": "unlink"}));
    assert_eq!(answer.get("error"), None);
    helper.wait_until_finished().unwrap();
    assert!(actions_sent(&google).contains(&46));
    assert!(!folder.0.join(SESSION_FILE).exists());
    assert!(!folder.0.join(FILES_FOLDER).exists());
}

#[test]
fn an_unreadable_command_is_answered_without_quoting_it() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    helper.write_line(r#"{"request": 7, "type": "send", "text": ["private words"]}"#);
    let answer = helper.wait_for("the answer to 7", |e| e["request"] == 7);
    let error = answer["error"].as_str().unwrap();
    assert!(
        error.starts_with("unreadable command: it has a field of the wrong type"),
        "{error}"
    );
    assert!(!error.contains("private"), "{error}");
    helper.stop().unwrap();
}
