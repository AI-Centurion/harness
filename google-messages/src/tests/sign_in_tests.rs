//! Signing in and pairing against the stand-in (PROTOCOL.md sections 3 to 5; HARNESS-EXCHANGE.md section 6).

use std::sync::Arc;

use serde_json::json;

use super::harness_side::{RunningHelper, TestFolder, linked_helper, made_up_cookies, wait_until};
use super::stand_in::{ACCOUNT_EMAIL, StandInGoogle};
use crate::session::SESSION_FILE;
use crate::sign_in::bot_check::BLOCKED;
use crate::transport::addresses::{SEND_MESSAGE, SIGN_IN};
use crate::wire::{Fields, JsonFields};

/// The actions of the requests the helper sent to the phone.
pub fn actions_sent(google: &StandInGoogle) -> Vec<i64> {
    google
        .requests_to(SEND_MESSAGE)
        .iter()
        .map(|r| {
            Fields::parse(&JsonFields::new(&r.json()).message(2).bytes(12))
                .unwrap()
                .int(2)
        })
        .collect()
}

#[test]
fn linking_shows_the_emoji_then_sends_linked_before_anything_about_the_account() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let helper = linked_helper(&google, &folder);
    let events = helper.events();
    let position = |kind: &str| {
        events
            .iter()
            .position(|e| e["type"] == kind || e["state"] == kind)
            .unwrap()
    };
    let linking = &events[position("linking")];
    assert!(!linking["emoji"].as_str().unwrap().is_empty());
    assert!(position("answer") < position("linking"));
    assert!(position("linking") < position("linked"));
    assert!(position("linked") < position("connected"));
    let connected = helper.wait_for_state("connected");
    assert_eq!(connected["account"], ACCOUNT_EMAIL);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(folder.0.join(SESSION_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(
            std::fs::metadata(&folder.0).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    assert_eq!(&actions_sent(&google)[..2], [44, 45]);
    wait_until("the take-over after linking", || {
        actions_sent(&google).contains(&16)
    });
    helper.stop().unwrap();
}

#[test]
fn a_sign_in_refused_on_the_phone_ends_unlinked_with_the_reason() {
    let google = Arc::new(StandInGoogle::new());
    google.phone().refusal = Some(27);
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    let answer = helper.ask(json!({"type": "sign_in", "cookies": made_up_cookies()}));
    assert_eq!(answer.get("error"), None);
    let unlinked = helper.wait_for_state("unlinked");
    assert_eq!(unlinked["error"], "The sign-in was refused on the phone.");
    helper.wait_until_finished().unwrap();
    assert!(!folder.0.join(SESSION_FILE).exists());
    assert!(!helper.events().iter().any(|e| e["type"] == "linked"));
}

#[test]
fn the_wrong_emoji_is_reported() {
    let google = Arc::new(StandInGoogle::new());
    google.phone().refusal = Some(5);
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    helper.ask(json!({"type": "sign_in", "cookies": made_up_cookies()}));
    assert_eq!(
        helper.wait_for_state("unlinked")["error"],
        "The wrong emoji was tapped on the phone. Try again."
    );
}

#[test]
fn a_phone_that_does_not_answer_fails_the_sign_in_and_cancels_it() {
    let google = Arc::new(StandInGoogle::new());
    google.phone().answers_opening = false;
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    let answer = helper.ask(json!({"type": "sign_in", "cookies": made_up_cookies()}));
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .starts_with("Your phone did not answer."),
        "{answer}"
    );
    assert_eq!(actions_sent(&google), [44, 47]);
}

#[test]
fn missing_cookies_fail_the_sign_in() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    let answer = helper.ask(json!({"type": "sign_in", "cookies": {"SID": "only"}}));
    assert_eq!(
        answer["error"],
        "Google's sign-in cookies are missing. Sign in again."
    );
}

#[test]
fn closing_the_input_while_the_emoji_shows_cancels_the_pairing() {
    let google = Arc::new(StandInGoogle::new());
    google.phone().answers_closing = false;
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    helper.ask(json!({"type": "sign_in", "cookies": made_up_cookies()}));
    helper.wait_for_state("linking");
    helper.stop().unwrap();
    assert_eq!(actions_sent(&google), [44, 45, 47]);
}

#[test]
fn the_bot_check_gives_a_script_and_its_answer_signs_in_as_that_browser() {
    let google = Arc::new(StandInGoogle::new());
    google.settings().bot_check = true;
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    let answer = helper.ask(json!({"type": "sign_in", "cookies": made_up_cookies()}));
    let script = answer["script"].as_str().unwrap();
    assert!(script.contains("E7HgEf") && script.contains("failure"));
    let result = json!({"answer": "made-up-token", "salt": "MADE-UP-SALT", "headers": {"user-agent": "Made-up Safari", "sec-ch-ua": "", "sec-ch-ua-mobile": "", "sec-ch-ua-platform": ""}});
    let checked = helper.ask(json!({"type": "sign_in_check", "result": result.to_string()}));
    assert_eq!(checked.get("error"), None, "{checked}");
    helper.wait_for("linked", |e| e["type"] == "linked");
    let retry = google.requests_to(SIGN_IN).pop().unwrap();
    let answer_field = JsonFields::new(&retry.json())
        .message(2)
        .message(39)
        .field(1)
        .clone();
    assert_eq!(answer_field, "made-up-token");
    assert_eq!(retry.header("user-agent"), Some("Made-up Safari"));
    assert_eq!(retry.header("sec-ch-ua"), None);
}

#[test]
fn a_second_bot_check_is_an_error_not_a_second_script() {
    let google = Arc::new(StandInGoogle::new());
    google.settings().bot_check = true;
    google.settings().bot_check_again = true;
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    helper.ask(json!({"type": "sign_in", "cookies": made_up_cookies()}));
    let result = json!({"answer": "t", "salt": "S", "headers": {"user-agent": "u"}});
    let checked = helper.ask(json!({"type": "sign_in_check", "result": result.to_string()}));
    assert_eq!(checked["error"], BLOCKED);
    assert_eq!(checked.get("script"), None);
}

#[test]
fn a_failed_bot_check_in_the_browser_is_an_error() {
    let google = Arc::new(StandInGoogle::new());
    google.settings().bot_check = true;
    let folder = TestFolder::new();
    let mut helper = RunningHelper::start(&google, &folder, true);
    helper.ask(json!({"type": "sign_in", "cookies": made_up_cookies()}));
    let checked = helper
        .ask(json!({"type": "sign_in_check", "result": json!({"failure": "no answer within 25 seconds"}).to_string()}));
    assert_eq!(checked["error"], BLOCKED);
}
