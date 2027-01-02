//! The live connection against the stand-in: dropped, refused, with an expired token, and with the phone offline
//! (PROTOCOL.md 7.4, 9.4 and 9.6).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::harness_side::{RunningHelper, TestFolder, fast_timing, linked_helper, wait_until};
use super::stand_in::StandInGoogle;
use super::to_hex;
use crate::live::connection::SESSION_REJECTED;
use crate::live::pings::PHONE_NOT_ANSWERING;
use crate::session::SESSION_FILE;
use crate::transport::addresses::REFRESH_TOKEN;

/// Links an account, stops the helper, and changes the saved session with `change`.
fn linked_and_stopped(
    google: &Arc<StandInGoogle>,
    folder: &TestFolder,
    change: impl Fn(&mut Value),
) {
    linked_helper(google, folder).stop().unwrap();
    let file = folder.0.join(SESSION_FILE);
    let mut session: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    change(&mut session);
    std::fs::write(&file, session.to_string()).unwrap();
}

fn is_state(event: &Value, state: &str) -> bool {
    event["type"] == "state" && event["state"] == state
}

#[test]
fn a_dropped_connection_is_opened_again() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let helper = linked_helper(&google, &folder);
    let opened = google.streams_opened();
    google.drop_connection();
    helper.wait_for_state("connecting");
    wait_until("the connection to open again", || {
        google.streams_opened() > opened
    });
    helper.wait_for_count("connected again", 2, |e| is_state(e, "connected"));
    helper.stop().unwrap();
}

#[test]
fn a_restart_with_a_saved_session_connects_without_signing_in() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    linked_and_stopped(&google, &folder, |_| {});
    let helper = RunningHelper::start(&google, &folder, false);
    helper.wait_for_state("connected");
    assert!(
        google.requests_to(REFRESH_TOKEN).is_empty(),
        "the token was not due"
    );
    helper.stop().unwrap();
}

#[test]
fn an_expired_token_is_refreshed_before_connecting() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    linked_and_stopped(&google, &folder, |session| {
        session["access_token_expiry"] = json!(0)
    });
    let helper = RunningHelper::start(&google, &folder, false);
    helper.wait_for_state("connected");
    assert_eq!(google.requests_to(REFRESH_TOKEN).len(), 1);
    let saved: Value =
        serde_json::from_slice(&std::fs::read(folder.0.join(SESSION_FILE)).unwrap()).unwrap();
    assert_eq!(saved["access_token"], to_hex(b"token-refreshed"));
    helper.stop().unwrap();
}

#[test]
fn a_refused_token_refresh_signs_out_and_forgets_the_session() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    linked_and_stopped(&google, &folder, |session| {
        session["access_token_expiry"] = json!(0)
    });
    google.settings().refresh_status = 401;
    let helper = RunningHelper::start(&google, &folder, false);
    assert_eq!(helper.wait_for_state("unlinked")["error"], SESSION_REJECTED);
    helper.wait_until_finished().unwrap();
    assert!(!folder.0.join(SESSION_FILE).exists());
}

#[test]
fn a_refused_live_connection_signs_out() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    linked_and_stopped(&google, &folder, |_| {});
    google.settings().stream_status = Some(401);
    let helper = RunningHelper::start(&google, &folder, false);
    assert_eq!(helper.wait_for_state("unlinked")["error"], SESSION_REJECTED);
    helper.wait_until_finished().unwrap();
    assert!(!folder.0.join(SESSION_FILE).exists());
}

#[test]
fn a_failing_server_is_tried_again_without_signing_out() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    linked_and_stopped(&google, &folder, |_| {});
    google.settings().stream_status = Some(503);
    let helper = RunningHelper::start(&google, &folder, false);
    wait_until("three tries", || google.streams_opened() >= 3);
    google.settings().stream_status = None;
    helper.wait_for_state("connected");
    assert!(!helper.events().iter().any(|e| is_state(e, "unlinked")));
    helper.stop().unwrap();
}

#[test]
fn a_phone_that_stops_answering_is_reported_and_its_return_too() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    linked_and_stopped(&google, &folder, |_| {});
    let timing = crate::client::Timing {
        ping_interval: Duration::from_millis(50),
        missed_ping_retry: Duration::from_millis(20),
        ping_reply: Duration::from_millis(100),
        ..fast_timing()
    };
    let helper = RunningHelper::start_with_timing(&google, &folder, false, timing);
    helper.wait_for_state("connected");
    google.phone().online = false;
    let offline = helper.wait_for("the phone not answering", |e| is_state(e, "disconnected"));
    assert_eq!(offline["error"], PHONE_NOT_ANSWERING);
    google.phone().online = true;
    wait_until("connected after the phone came back", || {
        let events = helper.events();
        let told = events
            .iter()
            .position(|e| is_state(e, "disconnected"))
            .unwrap();
        events[told..].iter().any(|e| is_state(e, "connected"))
    });
    helper.stop().unwrap();
}
