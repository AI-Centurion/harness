use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use ct_codecs::{Base64UrlSafeNoPadding, Encoder};
use serde_json::json;

use super::graph::{graph_address, Graph};
use super::http::{answer, config, Body, CallError, Reply, Request};
use super::refusals::{ADMINISTRATOR_MESSAGE, PERSONAL_ACCOUNT_MESSAGE};
use super::{client_id, sign_in, token, TEAMS};

fn query(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn this_build_says_it_has_no_client_id_rather_than_using_an_invented_one() {
    assert_eq!(client_id().unwrap_err(), "This build of Harness cannot sign in to Microsoft: it has no Microsoft client ID.");
}

#[test]
fn the_sign_in_page_asks_work_accounts_for_chats_files_and_a_refresh_token_with_pkce() {
    let page = sign_in::consent_page(&TEAMS, "c1", "http://localhost:53695/microsoft", "s", "ch");
    assert!(page.starts_with("https://login.microsoftonline.com/organizations/oauth2/v2.0/authorize?"), "{page}");
    assert!(page.contains("scope=Chat.ReadWrite%20Files.Read.All%20offline_access%20openid%20profile"), "{page}");
    assert!(page.contains("code_challenge=ch") && page.contains("code_challenge_method=S256") && page.contains("state=s"), "{page}");
    assert!(!page.contains("client_secret") && !page.contains("ChannelMessage"), "{page}");
}

#[test]
fn refused_consent_becomes_a_sentence_the_user_can_act_on() {
    let refused = |description: &str, subcode: &str| {
        sign_in::code(&query(&[("state", "s"), ("error", "access_denied"), ("error_description", description), ("error_subcode", subcode)]), "s").unwrap_err()
    };
    assert_eq!(refused("AADSTS90094: The grant requires admin permission.\r\nTrace ID: 1", ""), ADMINISTRATOR_MESSAGE);
    assert_eq!(refused("AADSTS65001: The user or administrator has not consented.", ""), ADMINISTRATOR_MESSAGE);
    assert_eq!(refused("AADSTS500200: User account is a personal Microsoft account.", ""), PERSONAL_ACCOUNT_MESSAGE);
    assert_eq!(refused("", "cancel"), "Microsoft sign-in was cancelled on Microsoft's page.");
    assert_eq!(refused("AADSTS65004: User declined to consent.", ""), "Microsoft sign-in was cancelled on Microsoft's page.");
    assert_eq!(refused("AADSTS50011: The redirect URI does not match.\nTrace ID: 2", ""), "Microsoft did not sign you in: AADSTS50011: The redirect URI does not match.");
    // Another sign-in's answer is ignored, whatever it says.
    let other = sign_in::code(&query(&[("state", "x"), ("error", "access_denied"), ("error_description", "AADSTS90094")]), "s").unwrap_err();
    assert!(other.contains("did not belong"), "{other}");
    assert_eq!(sign_in::code(&query(&[("state", "s"), ("code", "c")]), "s"), Ok("c".into()));
}

#[test]
fn a_permission_the_organization_left_out_fails_the_sign_in() {
    assert!(sign_in::check_scopes(&TEAMS, &["chat.readwrite".into(), "Files.Read.All".into()]).is_ok());
    let missing = sign_in::check_scopes(&TEAMS, &["Chat.ReadWrite".into()]).unwrap_err();
    assert!(missing.contains("your shared files") && missing.contains("administrator"), "{missing}");
}

fn id_token(claims: serde_json::Value) -> String {
    format!("h.{}.sig", Base64UrlSafeNoPadding::encode_to_string(claims.to_string()).unwrap())
}

#[test]
fn the_tokens_say_who_signed_in_and_a_renewal_may_come_without_an_id_token() {
    let claims = json!({ "name": "Will Jones", "preferred_username": "will@contoso.test", "oid": "u1", "tid": "t1" });
    let answer = json!({ "access_token": "a", "refresh_token": "r", "expires_in": 3599, "scope": "https://graph.microsoft.com/Chat.ReadWrite Files.Read.All", "id_token": id_token(claims) });
    let tokens = token::tokens(&answer).unwrap();
    assert_eq!(tokens.scopes, ["Chat.ReadWrite", "Files.Read.All"]);
    let identity = tokens.identity.unwrap();
    assert_eq!((identity.name.as_str(), identity.address.as_str(), identity.user_id.as_str(), identity.tenant_id.as_str()), ("Will Jones", "will@contoso.test", "u1", "t1"));
    assert_eq!(token::tokens(&json!({ "access_token": "a", "expires_in": 10 })).unwrap().identity, None);
    assert!(token::tokens(&json!({ "access_token": "a", "id_token": id_token(json!({ "name": "No ids" })) })).is_err());
    assert!(token::tokens(&json!({})).is_err());
}

#[test]
fn the_token_goes_only_to_graph() {
    assert_eq!(graph_address("me/chats").unwrap(), "https://graph.microsoft.com/v1.0/me/chats");
    assert_eq!(graph_address("https://graph.microsoft.com/v1.0/me/chats?$skiptoken=x").unwrap(), "https://graph.microsoft.com/v1.0/me/chats?$skiptoken=x");
    assert!(graph_address("https://contoso.sharepoint.com/file.pdf").is_err());
    assert!(graph_address("https://graph.microsoft.com.evil.test/v1.0/").is_err());
}

#[test]
fn a_reply_gives_the_body_a_redirect_or_microsofts_reason() {
    assert_eq!(answer(b"{\"a\":\n1}\n\n\n200".to_vec()).unwrap().body, b"{\"a\":\n1}");
    assert_eq!(answer(b"\nhttps://files.test/x\n\n302".to_vec()).unwrap().location.as_deref(), Some("https://files.test/x"));
    assert_eq!(answer(b"{}\n\n7\n429".to_vec()).unwrap_err(), CallError::Throttled(Duration::from_secs(7)));
    assert_eq!(answer(b"{}\n\n\n503".to_vec()).unwrap_err(), CallError::Throttled(Duration::from_secs(30)));
    assert!(matches!(answer(b"{\"error\":{\"code\":\"InvalidAuthenticationToken\",\"message\":\"Access token has expired.\"}}\n\n\n401".to_vec()), Err(CallError::SignInEnded(m)) if m.contains("expired")));
    assert!(matches!(answer(b"{}\n\n\n404".to_vec()), Err(CallError::NotFound(_))));
    assert!(matches!(answer(b"{\"error\":\"invalid_grant\",\"error_description\":\"AADSTS70008\"}\n\n\n400".to_vec()), Err(CallError::SignInEnded(_))));
    assert!(answer(b"no lines".to_vec()).is_err());
}

#[test]
fn a_request_carries_its_token_in_curls_config_and_follows_no_redirect() {
    let written = config(&Request { method: "POST", url: "https://graph.microsoft.com/v1.0/x".into(), token: Some("t".into()), body: Body::Json(json!({ "a": 1 })) });
    assert!(written.contains("Authorization: Bearer t") && written.contains("=https") && written.contains("retry-after"), "{written}");
    assert!(!written.contains("location"), "{written}");
}

#[test]
fn a_download_follows_graphs_redirect_without_the_token() {
    let calls = RefCell::new(Vec::new());
    let send = |r: &Request| {
        calls.borrow_mut().push((r.url.clone(), r.token.clone()));
        Ok(if r.token.is_some() { Reply { body: vec![], location: Some("https://files.test/d?sig=1".into()) } } else { Reply { body: b"pdf".to_vec(), location: None } })
    };
    let graph = Graph { token: "t".into(), send: &send };
    assert_eq!(graph.download("shares/u!x/driveItem/content").unwrap(), b"pdf");
    assert_eq!(calls.into_inner(), [("https://graph.microsoft.com/v1.0/shares/u!x/driveItem/content".to_string(), Some("t".to_string())), ("https://files.test/d?sig=1".to_string(), None)]);
    let plain = |_: &Request| Ok(Reply { body: vec![], location: Some("http://files.test/d".into()) });
    assert!(Graph { token: "t".into(), send: &plain }.download("x").is_err());
}
