//! Linking: the code, a new one when the phone scans it or it runs out, and the two-step password.

use std::time::Duration;

use grammers_client::tl;
use grammers_session::updates::UpdatesLike;
use tokio::sync::mpsc::channel;

use super::support::{helper, MadeUpAccount};
use crate::account::LoginStep;
use crate::commands::{answer, WRONG_PASSWORD};
use crate::connection::{is_login_token_change, link, now};
use crate::helper::LinkStep;
use crate::protocol::Command;

fn code(token: &str, expires_in: i64) -> LoginStep {
    LoginStep::Show { link: format!("tg://login?token={token}"), expires_at: now() + expires_in }
}

fn login_token_changed() -> UpdatesLike {
    UpdatesLike::Updates(tl::enums::Updates::UpdateShort(tl::types::UpdateShort { update: tl::enums::Update::LoginToken, date: 0 }))
}

fn account_with(steps: Vec<LoginStep>) -> MadeUpAccount {
    let account = MadeUpAccount::default();
    account.login_steps.lock().unwrap().extend(steps);
    account
}

#[tokio::test]
async fn a_scanned_code_is_asked_about_again_and_the_account_is_then_linked() {
    let (helper, written, _) = helper("scanned", account_with(vec![code("first", 30), LoginStep::SignedIn]));
    let (updates, mut received) = channel(4);
    updates.send(UpdatesLike::Updates(tl::enums::Updates::TooLong)).await.unwrap();
    updates.send(login_token_changed()).await.unwrap();
    link(&helper, &mut received).await.unwrap();
    let events = written.events();
    assert_eq!(events[0], serde_json::json!({ "type": "state", "state": "linking", "code": "tg://login?token=first" }));
    assert_eq!(events[1], serde_json::json!({ "type": "linked" }));
    assert_eq!(helper.link_step(), LinkStep::SignedIn);
}

#[tokio::test(start_paused = true)]
async fn a_code_that_runs_out_is_replaced() {
    let (helper, written, _) = helper("runs-out", account_with(vec![code("first", 30), code("second", -100), LoginStep::SignedIn]));
    let (_updates, mut received) = channel(4);
    link(&helper, &mut received).await.unwrap();
    let codes: Vec<_> = written.events().iter().filter_map(|e| e["code"].as_str().map(String::from)).collect();
    assert_eq!(codes, ["tg://login?token=first", "tg://login?token=second"]);
    assert_eq!(helper.account.asked(), ["login", "login", "login"]);
}

#[tokio::test]
async fn linking_ends_when_the_connection_does() {
    let (helper, _, _) = helper("connection-ends", account_with(vec![code("first", 30)]));
    let (updates, mut received) = channel(4);
    drop(updates);
    assert_eq!(link(&helper, &mut received).await, Err("The Telegram connection ended.".into()));
}

#[tokio::test]
async fn a_wrong_password_is_said_without_ending_the_link_and_the_right_one_links() {
    let (helper, written, _) = helper("password", account_with(vec![LoginStep::PasswordNeeded]));
    let (_updates, mut received) = channel(4);
    let linking = tokio::spawn({
        let helper = helper.clone();
        async move { link(&helper, &mut received).await }
    });
    while helper.link_step() != LinkStep::Password {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let password = |request, text: &str| Command { request, kind: "password".into(), text: text.into(), ..Command::default() };
    answer(&helper, password(1, "wrong horse")).await;
    assert_eq!(helper.link_step(), LinkStep::Password);
    answer(&helper, password(2, "right horse")).await;
    linking.await.unwrap().unwrap();
    let events = written.events();
    assert_eq!(events[0], serde_json::json!({ "type": "state", "state": "password", "password_hint": "a horse" }));
    assert_eq!(events[1], serde_json::json!({ "type": "answer", "request": 1, "error": WRONG_PASSWORD }));
    assert_eq!(events[2], serde_json::json!({ "type": "answer", "request": 2 }));
    assert_eq!(events[3], serde_json::json!({ "type": "linked" }));
    let everything = serde_json::to_string(&events).unwrap();
    assert!(!everything.contains("right horse") && !everything.contains("wrong horse"));
}

#[tokio::test]
async fn a_password_is_refused_while_telegram_is_not_asking_for_it() {
    let (helper, written, _) = helper("no-password", MadeUpAccount::default());
    answer(&helper, Command { request: 1, kind: "password".into(), text: "right horse".into(), ..Command::default() }).await;
    assert_eq!(written.events()[0]["error"], "Telegram is not asking for the password now.");
    assert!(helper.account.asked().is_empty());
}

#[test]
fn only_a_login_token_update_says_the_code_was_scanned() {
    assert!(is_login_token_change(&login_token_changed()));
    let within = |updates: Vec<tl::enums::Update>| {
        UpdatesLike::Updates(tl::enums::Updates::Updates(tl::types::Updates { updates, users: Vec::new(), chats: Vec::new(), date: 0, seq: 0 }))
    };
    assert!(is_login_token_change(&within(vec![tl::enums::Update::LoginToken])));
    assert!(!is_login_token_change(&within(vec![tl::enums::Update::Config])));
    assert!(!is_login_token_change(&UpdatesLike::Updates(tl::enums::Updates::TooLong)));
}
