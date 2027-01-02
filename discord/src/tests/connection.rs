//! The gateway connection: resuming after a drop, starting afresh when the session cannot resume, and stopping when
//! Discord rejects the sign-in.

use std::time::Duration;

use serde_json::json;

use super::fake_discord::FakeDiscord;
use super::made_up::*;
use super::support::{saved_session, RunningHelper, TOKEN};

#[test]
fn a_dropped_connection_resumes_where_it_was() {
    let fake = FakeDiscord::start();
    let helper = RunningHelper::start(&fake, "resumes", false, Some(saved_session()));
    let mut first = fake.next_connection();
    first.dispatch("READY", ready());
    first.dispatch("MESSAGE_CREATE", message(30, DIRECT, lena(), "See you at 8"));
    helper.message(&message_id(30));
    first.close(4000);

    helper.wait_for(|e| e["state"] == "disconnected");
    let mut second = fake.next_connection();
    assert_eq!(second.opening["op"], 6);
    assert_eq!(second.opening["d"], json!({ "token": TOKEN, "session_id": "made-up-session", "seq": 2 }));
    let connected_before = helper.events().iter().filter(|e| e["state"] == "connected").count();
    second.dispatch("RESUMED", json!({}));
    helper.wait_for(|_| helper.events().iter().filter(|e| e["state"] == "connected").count() > connected_before);
    helper.close().unwrap();
}

#[test]
fn a_session_discord_will_not_resume_starts_afresh() {
    let fake = FakeDiscord::start();
    let helper = RunningHelper::start(&fake, "afresh", false, Some(saved_session()));
    let mut first = fake.next_connection();
    first.dispatch("READY", ready());
    helper.wait_for(|e| e["state"] == "connected");
    first.send(json!({ "op": 9, "d": false }));
    let second = fake.next_connection();
    assert_eq!(second.opening["op"], 2);
    helper.close().unwrap();
}

#[test]
fn a_rejected_sign_in_stops_the_helper_and_erases_it() {
    let fake = FakeDiscord::start();
    let helper = RunningHelper::start(&fake, "signed-out", false, Some(saved_session()));
    let first = fake.next_connection();
    first.close(4004);
    helper.wait_for(|e| e["state"] == "unlinked" && e["error"] == crate::SIGNED_OUT);
    assert!(helper.has_ended());
    assert!(!helper.folder.join("session.json").exists());
    assert!(!fake.connects_within(Duration::from_millis(500)), "no retry with a rejected sign-in");
}

#[test]
fn closing_the_input_ends_the_connection() {
    let fake = FakeDiscord::start();
    let helper = RunningHelper::start(&fake, "closes", false, Some(saved_session()));
    let mut first = fake.next_connection();
    first.dispatch("READY", ready());
    helper.wait_for(|e| e["state"] == "connected");
    assert_eq!(helper.close(), Ok(()));
}
