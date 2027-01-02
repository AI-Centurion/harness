use serde_json::{Value, json};

use super::made_up::{MARIA, WITH_MARIA, message};
use super::running::{Running, new_folder};
use super::stand_in::StandIn;
use crate::start::SIGN_IN_AGAIN;

fn sign_in(li_at: &str) -> Value {
    json!({ "type": "sign_in", "cookies": { "li_at": li_at, "JSESSIONID": "\"ajax:7\"" } })
}

#[test]
fn a_refused_sign_in_or_a_security_check_is_answered_with_a_reason() {
    let stand_in = StandIn::start();
    let mut running = Running::start(stand_in.clone(), new_folder(), true);
    assert_eq!(
        running.ask(
            1,
            json!({ "type": "sign_in", "cookies": { "li_at": "good" } })
        )["error"],
        "LinkedIn's sign-in gave no session. Try again."
    );
    assert_eq!(
        running.ask(2, sign_in("expired"))["error"],
        "LinkedIn did not accept the sign-in. Try again."
    );
    *stand_in.security_check.lock().unwrap() = true;
    assert_eq!(
        running.ask(3, sign_in("good"))["error"],
        "LinkedIn wants a security check first. Finish it in the sign-in window, then try again."
    );
    assert!(running.events().iter().all(|e| e["type"] != "linked"));
    running.close();
}

#[test]
fn the_session_is_kept_privately_and_after_a_restart_only_messages_since_open_tabs() {
    let (stand_in, folder) = (StandIn::start(), new_folder());
    let mut running = Running::start(stand_in.clone(), folder.clone(), true);
    running.ask(1, sign_in("good"));
    running.wait_for("connected", |e| e["state"] == "connected");
    running.close();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode =
            |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(
            (mode(&folder), mode(&folder.join("linkedin-session.json"))),
            (0o700, 0o600)
        );
    }

    let new = message(
        "maria-26",
        1_700_000_000_000 + 26 * 60_000,
        MARIA,
        "Still on for Friday?",
    );
    stand_in
        .inbox
        .lock()
        .unwrap()
        .conversation(WITH_MARIA)
        .messages
        .push(new);
    let running = Running::start(stand_in, folder, false);
    let update = running.wait_for("the message since", |e| {
        e["type"] == "update" && e.to_string().contains("maria-26")
    });
    assert_eq!(
        (
            update["history"].as_bool(),
            update["messages"].as_array().map(Vec::len)
        ),
        (None, Some(1))
    );
    running.wait_for("connected", |e| {
        e["state"] == "connected" && e["account"] == "Will Hart"
    });
    running.close();
}

#[test]
fn a_session_linkedin_ends_signs_out_and_is_deleted() {
    let (stand_in, folder) = (StandIn::start(), new_folder());
    let mut running = Running::start(stand_in.clone(), folder.clone(), true);
    running.ask(1, sign_in("good"));
    running.wait_for("connected", |e| e["state"] == "connected");
    *stand_in.session.lock().unwrap() = "a new one".into();
    running.wait_for("signed out", |e| {
        e["state"] == "unlinked" && e["error"] == "LinkedIn ended the session. Sign in again."
    });
    running.ended().unwrap();
    assert!(!folder.join("linkedin-session.json").exists());

    let mut again = Running::start(stand_in, folder, false);
    again.wait_for("sign in again", |e| {
        e["state"] == "unlinked" && e["error"] == SIGN_IN_AGAIN
    });
    again.ended().unwrap();
}

#[test]
fn a_security_check_while_connected_signs_out_and_unlinking_deletes_the_session() {
    let (stand_in, folder) = (StandIn::start(), new_folder());
    let mut running = Running::start(stand_in.clone(), folder.clone(), true);
    running.ask(1, sign_in("good"));
    running.wait_for("connected", |e| e["state"] == "connected");
    *stand_in.security_check.lock().unwrap() = true;
    running.wait_for("signed out", |e| {
        e["state"] == "unlinked"
            && e["error"] == "LinkedIn asked for a security check. Sign in again."
    });
    running.ended().unwrap();

    *stand_in.security_check.lock().unwrap() = false;
    let mut linked = Running::start(stand_in, new_folder(), true);
    linked.ask(1, sign_in("good"));
    assert_eq!(
        linked.ask(2, json!({ "type": "unlink" }))["error"],
        Value::Null
    );
    linked.ended().unwrap();
    assert!(!linked.folder.join("linkedin-session.json").exists());
}
