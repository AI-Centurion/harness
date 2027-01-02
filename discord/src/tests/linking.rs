//! Signing in with the token from Discord's page, the first READY's older messages, and disconnecting.

use serde_json::json;

use super::fake_discord::FakeDiscord;
use super::made_up::*;
use super::support::{saved_session, RunningHelper, TOKEN};
use crate::commands::NOT_ACCEPTED;
use crate::session::SessionFile;

#[test]
fn the_token_links_the_account_saves_it_and_never_shows_in_the_output() {
    let fake = FakeDiscord::start();
    fake.answer("GET", "/users/@me", 200, me());
    fake.answer("GET", &format!("/channels/{DIRECT}/messages?limit=20"), 200, json!([message(10, DIRECT, lena(), "Are you coming tonight?"), message(4, DIRECT, me(), "Hi!")]));
    let mut helper = RunningHelper::start(&fake, "links", true, None);

    let answer = helper.ask(json!({ "type": "sign_in", "token": TOKEN }));
    assert_eq!(answer.get("error"), None);
    helper.wait_for(|e| e["type"] == "linked");
    assert_eq!(SessionFile::in_folder(&helper.folder).read().unwrap(), Some(saved_session()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(helper.folder.join("session.json")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let mut gateway = fake.next_connection();
    assert_eq!(gateway.opening["op"], 2);
    assert_eq!(gateway.opening["d"]["token"], TOKEN);
    assert_eq!(gateway.opening["d"].get("presence"), None, "the user's status is left as they set it");
    gateway.dispatch("READY", ready());
    helper.wait_for(|e| e["state"] == "connected" && e["account"] == "Will Carter");

    let (update, newest) = helper.message(&message_id(10));
    assert_eq!(update["history"], true, "what came before linking opens no tab");
    assert_eq!(newest["read"], false);
    assert_eq!(update["conversations"][0], json!({ "address": DIRECT, "name": "Lena Fischer", "group": false, "muted": false }));
    let (_, mine) = helper.message(&message_id(4));
    assert_eq!((mine["from_me"].clone(), mine["read"].clone()), (json!(true), json!(true)));

    assert!(fake.asked().iter().all(|a| a.authorization == TOKEN));
    assert!(!helper.output().contains(TOKEN));
    helper.close().unwrap();
}

#[test]
fn a_rejected_token_is_answered_without_saving_or_repeating_it() {
    let fake = FakeDiscord::start();
    fake.answer("GET", "/users/@me", 401, json!({ "message": "401: Unauthorized" }));
    let mut helper = RunningHelper::start(&fake, "rejected", true, None);
    let answer = helper.ask(json!({ "type": "sign_in", "token": TOKEN }));
    assert_eq!(answer["error"], NOT_ACCEPTED);
    assert_eq!(SessionFile::in_folder(&helper.folder).read().unwrap(), None);
    assert!(!helper.output().contains(TOKEN));
    assert!(!helper.events().iter().any(|e| e["type"] == "linked"));
    helper.close().unwrap();
}

#[test]
fn an_unreadable_command_is_answered_without_quoting_it() {
    let fake = FakeDiscord::start();
    let mut helper = RunningHelper::start(&fake, "unreadable", true, None);
    let answer = helper.ask(json!({ "type": "sign_in", "token": { "not": TOKEN } }));
    assert_eq!(answer["error"], "unreadable command");
    assert!(!helper.output().contains(TOKEN));
    helper.close().unwrap();
}

#[test]
fn with_no_saved_sign_in_the_helper_says_to_sign_in_again() {
    let fake = FakeDiscord::start();
    let helper = RunningHelper::start(&fake, "nothing-saved", false, None);
    helper.wait_for(|e| e["state"] == "unlinked" && e["error"] == crate::SIGNED_OUT);
    assert!(helper.has_ended());
}

#[test]
fn disconnecting_signs_out_and_erases_the_sign_in_and_files() {
    let fake = FakeDiscord::start();
    fake.answer("POST", "/auth/logout", 204, json!(null));
    let mut helper = RunningHelper::start(&fake, "disconnects", false, Some(saved_session()));
    let mut gateway = fake.next_connection();
    gateway.dispatch("READY", ready());
    helper.wait_for(|e| e["state"] == "connected");
    std::fs::write(helper.folder.join("media").join("1001_1_0"), "made-up file").unwrap();

    let answer = helper.ask(json!({ "type": "unlink" }));
    assert_eq!(answer.get("error"), None);
    assert!(fake.was_asked("POST /auth/logout"));
    helper.wait_for(|e| e["state"] == "unlinked");
    assert!(helper.has_ended());
    assert!(!helper.folder.join("session.json").exists());
    assert!(!helper.folder.join("media").exists());
}
