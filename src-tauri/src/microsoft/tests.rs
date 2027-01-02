use std::cell::RefCell;
use std::sync::Mutex;

use serde_json::{json, Value};

use super::api::{answer, segment, with_preferences, Body, CallError, Graph, Request};
use super::token::{self, Access};
use super::{account, choose_client_id, sign_in, SignIn, OUTLOOK};
use crate::db;
use crate::oauth::keychain::Keychain;

/// Runs `test` with calls that `answers` replies to, by address; returns the addresses asked for.
fn with_graph(answers: impl Fn(&str) -> Value, test: impl FnOnce(&Graph)) -> Vec<String> {
    let asked = RefCell::new(Vec::new());
    let send = |r: &Request| {
        asked.borrow_mut().push(r.url.clone());
        Ok(answers(&r.url).to_string().into_bytes())
    };
    test(&Graph { token: "t".into(), send: &send });
    asked.into_inner()
}

/// A sign-in of the test's own, whose access token runs out at `expires_at`.
fn test_sign_in(expires_at: i64) -> SignIn {
    SignIn {
        page: "Outlook",
        account_key: "test_account",
        keychain: Keychain { item: "Harness test", service: "Test" },
        scopes: &[("Mail.Send", "sending email")],
        access: Mutex::new(Some(Access { token: "kept".into(), expires_at })),
    }
}

#[test]
fn a_build_without_a_client_id_says_so_before_the_browser_opens() {
    assert!(choose_client_id("").unwrap_err().contains("no Microsoft client ID"));
    assert_eq!(choose_client_id("abc"), Ok("abc"));
}

#[test]
fn the_sign_in_page_asks_for_outlooks_permissions_on_the_common_authority_with_pkce() {
    let page = sign_in::consent_page(&OUTLOOK, "id", "http://localhost:1/microsoft", "s", "c");
    assert!(page.starts_with("https://login.microsoftonline.com/common/oauth2/v2.0/authorize?"), "{page}");
    assert!(page.contains("scope=Mail.ReadWrite%20Mail.Send%20offline_access%20User.Read"), "{page}");
    assert!(page.contains("code_challenge=c") && page.contains("code_challenge_method=S256") && page.contains("state=s"), "{page}");
    assert!(!page.contains("secret"), "{page}");
}

#[test]
fn a_sign_in_needs_every_permission_however_microsoft_writes_it() {
    let granted = |scopes: &[&str]| sign_in::check_scopes(&OUTLOOK, &scopes.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert!(granted(&["https://graph.microsoft.com/Mail.ReadWrite", "https://graph.microsoft.com/Mail.Send"]).is_ok());
    assert!(granted(&["mail.readwrite", "Mail.Send", "User.Read"]).is_ok());
    assert!(granted(&["Mail.ReadWrite"]).unwrap_err().contains("sending email"));
}

#[test]
fn a_renewal_may_bring_a_new_refresh_token_which_the_keychain_can_hold() {
    let renewed = token::tokens(&json!({ "access_token": "a", "refresh_token": "M.C5_BAY.0.U.-C!x*y$z", "expires_in": 3599, "scope": "Mail.Send offline_access" })).unwrap();
    assert_eq!(renewed.refresh.as_deref(), Some("M.C5_BAY.0.U.-C!x*y$z"));
    let saved = token::for_keychain(renewed.refresh.as_ref().unwrap()).unwrap();
    assert!(saved.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'), "{saved}");
    assert_eq!(token::from_keychain(&saved).as_deref(), Some("M.C5_BAY.0.U.-C!x*y$z"));
    assert!(token::tokens(&json!({})).is_err());
}

#[test]
fn a_token_that_has_not_run_out_is_used_and_a_signed_out_account_says_where_to_connect() {
    let c = Mutex::new(db::open(":memory:").unwrap());
    let sign_in = test_sign_in(token::now() + 3600);
    let signed_out = token::access(&sign_in, &c).unwrap_err();
    assert!(matches!(&signed_out, CallError::SignInEnded(why) if why.starts_with("Outlook is not connected.")), "{signed_out:?}");
    account::save(&c.lock().unwrap(), &sign_in, &account::Account { email: "will@acme.test".into() }).unwrap();
    assert_eq!(token::access(&sign_in, &c), Ok("kept".into()));
}

#[test]
fn graph_is_asked_for_ids_that_survive_a_move_and_a_refusal_gives_microsofts_reason() {
    let request = Request { method: "GET", url: "https://graph.microsoft.com/v1.0/me".into(), token: Some("t".into()), body: Body::None };
    let written = with_preferences(&request);
    assert!(written.contains("Prefer: IdType=\\\"ImmutableId\\\"") && written.contains("Authorization: Bearer t"), "{written}");
    let tokens = with_preferences(&Request { url: "https://login.microsoftonline.com/common/oauth2/v2.0/token".into(), ..request });
    assert!(!tokens.contains("Prefer"), "{tokens}");
    assert_eq!(answer(b"{\"error\":{\"code\":\"x\",\"message\":\"Gone\"}}\n410".to_vec()).unwrap_err(), CallError::NotFound("Microsoft refused this: Gone".into()));
    assert!(matches!(answer(b"{\"error\":\"invalid_grant\",\"error_description\":\"AADSTS\"}\n400".to_vec()), Err(CallError::SignInEnded(_))));
    assert!(matches!(answer(b"\n401".to_vec()), Err(CallError::SignInEnded(_))));
}

#[test]
fn graph_follows_only_its_own_addresses_and_ids_go_in_one_segment() {
    let asked = with_graph(|_| json!({}), |g| {
        assert!(g.follow("https://graph.microsoft.com/v1.0/me/messages?$skip=50").is_ok());
        assert!(g.follow("https://evil.test/steal").is_err());
    });
    assert_eq!(asked, ["https://graph.microsoft.com/v1.0/me/messages?$skip=50"]);
    assert_eq!(segment("AAk/ALg=="), "AAk%2FALg%3D%3D");
}
