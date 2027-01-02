//! Calls to Google: what each needs, and what the user reads when one fails.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::super::api::{config, json as read_json, send, Body, CallError, Google, Request};
use super::super::{account, contacts, token, SignIn, DRIVE_AND_CONTACTS, GMAIL};
use super::with_google;
use crate::oauth::keychain::Keychain;
use crate::{db, google, Db};

/// A sign-in with no tokens in the Keychain.
static WITHOUT_TOKENS: SignIn =
    SignIn { page: "Google", account_key: "google_account", keychain: Keychain { item: "Harness test, never saved", service: "Google" }, scopes: &[] };

fn database() -> Db {
    Mutex::new(db::open(":memory:").unwrap())
}

fn save_account(db: &Db, sign_in: &SignIn, expires_at: i64) {
    account::save(&db.lock().unwrap(), sign_in, &account::Account { email: "jo@acme.test".into(), expires_at }).unwrap();
}

#[test]
fn signed_out_every_call_says_where_to_connect() {
    let db = database();
    let error = "Google is not connected. Connect it in Settings, under Connections.";
    assert_eq!(google::recent_drive_items(&db), Err(error.into()));
    assert_eq!(google::find_drive_items(&db, "plan"), Err(error.into()));
    assert_eq!(google::name_contact(&db, "+15550100", "Jo"), Err(error.into()));
    assert!(matches!(GMAIL.google(&db), Err(CallError::SignInEnded(why)) if why.starts_with("Gmail is not connected.")));
}

#[test]
fn the_status_has_the_signed_in_accounts_address() {
    let db = database();
    assert_eq!(google::status(&db).unwrap().email, None);
    save_account(&db, &DRIVE_AND_CONTACTS, 0);
    assert_eq!(google::status(&db).unwrap().email.as_deref(), Some("jo@acme.test"));
    assert_eq!(GMAIL.email(&db), Ok(None));
    account::clear(&db.lock().unwrap(), &DRIVE_AND_CONTACTS).unwrap();
    assert_eq!(google::status(&db).unwrap().email, None);
}

#[test]
fn a_sign_in_whose_tokens_are_gone_asks_to_sign_in_again() {
    let db = database();
    for expires_at in [0, token::now() + 3600] {
        save_account(&db, &WITHOUT_TOKENS, expires_at);
        let error = token::access(&WITHOUT_TOKENS, &db).unwrap_err();
        assert_eq!(error, CallError::SignInEnded("The Google sign-in is not in the Keychain. Sign in again in Settings, under Google.".into()));
    }
}

#[test]
fn a_token_that_could_break_out_of_its_quotes_is_not_saved() {
    let tokens = token::tokens(&json!({ "access_token": "a\" -w \"b", "refresh_token": "r", "scope": "x y" })).unwrap();
    assert_eq!((tokens.refresh.as_deref(), tokens.expires_in, tokens.scopes.len()), (Some("r"), 0, 2));
    assert!(token::save(&WITHOUT_TOKENS, &tokens).unwrap_err().contains("was not saved"));
}

#[test]
fn an_unreachable_google_says_so() {
    // Port 1 has no server, so curl fails without leaving this computer.
    let request = Request { method: "GET", url: "https://127.0.0.1:1/".into(), token: None, body: Body::None };
    assert_eq!(send(&request), Err(CallError::Other("Could not reach Google.".into())));
    assert_eq!(read_json(b"<html>"), Err(CallError::Other("Google's answer could not be read.".into())));
}

#[test]
fn a_form_is_sent_encoded() {
    let request = Request { method: "POST", url: "https://x.test".into(), token: None, body: Body::Form(vec![("code", "a b".into())]) };
    let written = config(&request);
    assert!(written.contains("data-urlencode = \"code=a b\"") && !written.contains("Authorization"), "{written}");
}

#[test]
fn a_change_answered_with_nothing_worked() {
    let nothing = |_: &Request| Ok(Vec::new());
    assert_eq!(Google { token: "t".into(), send: &nothing }.change("POST", "https://x.test", json!({})), Ok(Value::Null));
}

#[test]
fn a_contact_on_the_second_page_is_found() {
    let answers = |method: &str, url: &str| match method {
        "GET" if url.contains("pageToken=two") => json!({ "connections": [{ "resourceName": "people/c2", "phoneNumbers": [{ "value": "+1 555 0100" }] }] }),
        "GET" => json!({ "connections": [], "nextPageToken": "two" }),
        _ => json!({}),
    };
    let calls = with_google(answers, |g| contacts::save_name(g, "+15550100", "Al").unwrap());
    assert_eq!(calls.iter().map(|c| c.0).collect::<Vec<_>>(), ["GET", "GET", "PATCH"]);
}
