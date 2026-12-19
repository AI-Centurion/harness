use std::collections::HashMap;

use serde_json::json;

use super::store::{self, Workspace};
use super::{api, callback, oauth, pkce};

#[test]
fn the_challenge_is_the_rfc_7636_example() {
    // RFC 7636 appendix B.
    assert_eq!(
        pkce::challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap(),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn random_tokens_are_43_url_safe_characters_and_differ() {
    let (a, b) = (pkce::random_token().unwrap(), pkce::random_token().unwrap());
    assert_eq!(a.len(), 43);
    assert!(a
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    assert_ne!(a, b);
}

#[test]
fn the_authorize_url_asks_for_user_scopes_with_s256() {
    let url = oauth::authorize_url("http://localhost:53682/slack", "st", "ch");
    assert!(url.starts_with("https://slack.com/oauth/v2/authorize?client_id=92743494643.12943569636338&user_scope=search%3Aread%2C"));
    assert!(url.contains("&redirect_uri=http%3A%2F%2Flocalhost%3A53682%2Fslack&state=st&code_challenge=ch&code_challenge_method=S256"));
    assert!(url.contains("%2Cchat%3Awrite%2Cfiles%3Aread%2Cfiles%3Awrite&redirect_uri="));
    assert!(!url.contains("&scope="));
}

#[test]
fn only_a_get_of_slash_slack_carries_a_query() {
    let q = callback::query("GET /slack?code=1.2%2B3&state=a+b HTTP/1.1").unwrap();
    assert_eq!(q["code"], "1.2+3");
    assert_eq!(q["state"], "a b");
    assert_eq!(callback::query("GET /slack HTTP/1.1"), Some(HashMap::new()));
    assert_eq!(callback::query("GET /favicon.ico HTTP/1.1"), None);
    assert_eq!(callback::query("POST /slack?code=1 HTTP/1.1"), None);
    assert_eq!(callback::query(""), None);
}

fn answer(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn the_code_is_taken_only_with_this_sign_ins_state() {
    assert_eq!(
        oauth::code(&answer(&[("code", "c"), ("state", "s")]), "s"),
        Ok("c".into())
    );
    assert!(
        oauth::code(&answer(&[("code", "c"), ("state", "other")]), "s")
            .unwrap_err()
            .contains("did not belong")
    );
    assert!(oauth::code(&answer(&[("code", "c")]), "s").is_err());
    assert!(
        oauth::code(&answer(&[("error", "access_denied"), ("state", "s")]), "s")
            .unwrap_err()
            .contains("cancelled")
    );
    assert!(
        oauth::code(&answer(&[("error", "invalid_scope"), ("state", "s")]), "s")
            .unwrap_err()
            .contains("invalid_scope")
    );
    assert!(oauth::code(&answer(&[("state", "s")]), "s")
        .unwrap_err()
        .contains("without a code"));
}

#[test]
fn tokens_come_from_the_authed_user() {
    let v = json!({
        "ok": true,
        "authed_user": { "id": "U1", "access_token": "xoxe.xoxp-1-a", "refresh_token": "xoxe-1-r", "expires_in": 43200, "scope": "search:read,chat:write" },
        "team": { "id": "T1", "name": "Acme" }
    });
    let t = api::tokens(&v).unwrap();
    assert_eq!(
        (t.access.as_str(), t.refresh.as_str(), t.expires_in),
        ("xoxe.xoxp-1-a", "xoxe-1-r", 43200)
    );
    assert_eq!(
        (t.user_id.as_str(), t.team_id.as_str(), t.team.as_str()),
        ("U1", "T1", "Acme")
    );
    assert_eq!(t.scopes, ["search:read", "chat:write"]);
    assert!(api::tokens(&json!({ "ok": true, "authed_user": { "id": "U1" } })).is_err());
}

#[test]
fn a_token_slack_gave_no_expiry_or_scopes_never_expires_and_has_no_scopes() {
    let t = api::tokens(
        &json!({ "ok": true, "authed_user": { "id": "U1", "access_token": "xoxp-a" } }),
    )
    .unwrap();
    assert_eq!(t.expires_in, 0);
    assert!(t.scopes.is_empty());
}

#[test]
fn a_sign_in_keeps_the_team_the_user_and_the_scopes_but_never_a_token() {
    let tokens = api::Tokens {
        access: "xoxp-a".into(),
        refresh: "xoxe-r".into(),
        expires_in: 0,
        user_id: "U1".into(),
        team_id: "T1".into(),
        team: "Acme".into(),
        scopes: workspace().scopes,
    };
    let who = api::Who {
        user: "will".into(),
        url: "https://acme.slack.com/".into(),
    };
    assert_eq!(oauth::workspace(tokens, who), workspace());
}

#[test]
fn the_curl_config_quotes_values_and_sends_the_token_as_a_header() {
    let config = api::config("auth.test", Some("xoxp-1"), &[("text", "say \"hi\"\nnow")]);
    assert!(config.starts_with("url = \"https://slack.com/api/auth.test\"\nproto = \"=https\"\n"));
    assert!(config.contains("header = \"Authorization: Bearer xoxp-1\"\n"));
    assert!(config.contains("data-urlencode = \"text=say \\\"hi\\\"\\nnow\"\n"));
    assert!(!api::config("oauth.v2.access", None, &[]).contains("Authorization"));
}

fn workspace() -> Workspace {
    Workspace {
        team_id: "T1".into(),
        team: "Acme".into(),
        url: "https://acme.slack.com/".into(),
        user_id: "U1".into(),
        user: "will".into(),
        expires_at: 0,
        scopes: ["search:read", "chat:write", "files:read", "files:write"]
            .map(String::from)
            .to_vec(),
    }
}

#[test]
fn signing_in_switches_mentions_on_and_signing_out_forgets_both() {
    let c = crate::db::open(":memory:").unwrap();
    assert_eq!(
        store::status(&c).unwrap(),
        store::Status {
            workspace: None,
            mentions: false,
            needs_resign_in: false
        }
    );
    assert!(store::set_mentions(&c, true).is_err());
    assert_eq!(
        store::save(&c, &workspace()).unwrap(),
        store::Status {
            workspace: Some(workspace()),
            mentions: true,
            needs_resign_in: false
        }
    );
    store::set_mentions(&c, false).unwrap();
    assert!(!store::status(&c).unwrap().mentions);
    assert_eq!(
        store::clear(&c).unwrap(),
        store::Status {
            workspace: None,
            mentions: false,
            needs_resign_in: false
        }
    );
}

#[test]
fn a_sign_in_without_chat_write_or_files_read_or_from_before_scopes_were_kept_needs_signing_in_again(
) {
    let c = crate::db::open(":memory:").unwrap();
    store::save(
        &c,
        &Workspace {
            scopes: vec!["search:read".into()],
            ..workspace()
        },
    )
    .unwrap();
    assert!(store::status(&c).unwrap().needs_resign_in);
    store::save(
        &c,
        &Workspace {
            scopes: ["chat:write", "files:write"].map(String::from).to_vec(),
            ..workspace()
        },
    )
    .unwrap();
    assert!(store::status(&c).unwrap().needs_resign_in);
    let old = serde_json::json!({ "team_id": "T1", "team": "Acme", "url": "", "user_id": "U1", "user": "will", "expires_at": 0 });
    crate::db::set_setting(&c, "slack_workspace", &old.to_string()).unwrap();
    assert!(store::status(&c).unwrap().needs_resign_in);
}

mod agent;
mod files;
mod format;
mod mentions;
mod tabs;
mod triage;
mod voice;

#[test]
fn a_refresh_answer_has_its_tokens_at_the_top() {
    let v = json!({ "ok": true, "access_token": "xoxe.xoxp-2", "refresh_token": "xoxe-2", "expires_in": 43200, "user_id": "U1", "team": { "id": "T1", "name": "Acme" } });
    let t = api::tokens(&v).unwrap();
    assert_eq!(
        (
            t.access.as_str(),
            t.refresh.as_str(),
            t.expires_in,
            t.user_id.as_str()
        ),
        ("xoxe.xoxp-2", "xoxe-2", 43200, "U1")
    );
}

#[test]
fn a_token_is_renewed_in_its_last_five_minutes_and_one_that_never_runs_out_is_not() {
    let at = |expires_at| Workspace {
        expires_at,
        ..workspace()
    };
    assert!(!super::token::needs_renewal(&at(0), 1_000_000));
    assert!(!super::token::needs_renewal(&at(1_000_301), 1_000_000));
    assert!(super::token::needs_renewal(&at(1_000_299), 1_000_000));
    assert!(super::token::needs_renewal(&at(999_000), 1_000_000));
}
