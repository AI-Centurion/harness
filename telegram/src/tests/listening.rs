//! Start-up: signed in already, or linked now, then who is signed in and the chats.

use std::sync::atomic::Ordering;

use grammers_client::sender::RpcError;
use grammers_client::{tl, InvocationError};
use serde_json::json;
use tokio::sync::mpsc::channel;

use super::support::{helper, MadeUpAccount};
use crate::account::LoginStep;
use crate::listening::{is_signed_out, sign_in};

#[tokio::test]
async fn a_signed_in_session_connects_and_fetches_only_the_chats() {
    let account = MadeUpAccount::default();
    account.signed_in.store(true, Ordering::SeqCst);
    let (helper, written, _) = helper("signed-in", account);
    let (_updates, mut received) = channel(1);
    assert_eq!(sign_in(&helper, &mut received).await, Ok("999".into()));
    assert_eq!(helper.own.get().map(String::as_str), Some("999"));
    assert_eq!(written.events()[..2], [json!({ "type": "state", "state": "connecting" }), json!({ "type": "state", "state": "connected", "account": "Sam" })]);
    assert_eq!(helper.account.asked(), ["dialogs"]);
}

#[tokio::test]
async fn a_new_link_is_said_before_connecting() {
    let account = MadeUpAccount::default();
    account.login_steps.lock().unwrap().push_back(LoginStep::SignedIn);
    let (helper, written, _) = helper("new-link", account);
    let (_updates, mut received) = channel(1);
    sign_in(&helper, &mut received).await.unwrap();
    let kinds: Vec<_> = written.events().iter().map(|e| format!("{} {}", e["type"].as_str().unwrap(), e["state"].as_str().unwrap_or(""))).collect();
    assert_eq!(kinds[..3], ["state connecting", "linked ", "state connected"]);
}

#[test]
fn only_a_refused_sign_in_counts_as_signed_out() {
    let rpc = |code, name: &str| InvocationError::Rpc(RpcError::from(tl::types::RpcError { error_code: code, error_message: name.into() }));
    assert!(is_signed_out(&rpc(401, "AUTH_KEY_UNREGISTERED")));
    assert!(!is_signed_out(&rpc(420, "FLOOD_WAIT_3")));
    assert!(!is_signed_out(&InvocationError::Io(std::io::Error::other("closed"))));
}
