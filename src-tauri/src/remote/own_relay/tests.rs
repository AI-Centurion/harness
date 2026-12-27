use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::json;

use super::api::{self, Body, Part, Request};
use super::deploy::{self, Worker};
use super::*;

#[test]
fn the_token_goes_in_a_header_of_the_config_never_in_the_url() {
    let body = json!({ "a": "b\"c" });
    let r = Request { method: "PUT", url: "https://api.cloudflare.com/x".into(), token: "tok", headers: &[("H", "v")], body: Body::Json(&body) };
    let config = api::config(&r);
    assert!(config.starts_with("url = \"https://api.cloudflare.com/x\"\nproto = \"=https\"\n"));
    assert!(config.contains("request = PUT\nheader = \"Authorization: Bearer tok\"\nheader = \"H: v\"\n"));
    assert!(config.contains("data-binary = \"{\\\"a\\\":\\\"b\\\\\\\"c\\\"}\"\n"));
}

#[test]
fn a_multipart_upload_sends_each_file_with_its_type() {
    let parts = [Part { name: "metadata".into(), file: PathBuf::from("/tmp/m.json"), mime: "application/json" }];
    let r = Request { method: "PUT", url: "https://x.test".into(), token: "", headers: &[], body: Body::Multipart(&parts) };
    let config = api::config(&r);
    assert!(config.contains("form = \"metadata=@/tmp/m.json;type=application/json\"\n"));
    assert!(!config.contains("Authorization"));
}

#[test]
fn an_api_answer_gives_its_result_or_its_errors() {
    assert_eq!(api::check(json!({ "success": true, "result": { "x": 1 } }), "do it"), Ok(json!({ "x": 1 })));
    let refused = json!({ "success": false, "errors": [{ "code": 10007, "message": "no subdomain" }] });
    assert_eq!(api::codes(&refused), [10007]);
    assert_eq!(api::check(refused, "do it"), Err("Cloudflare refused to do it: no subdomain (10007)".into()));
}

#[test]
fn the_consent_page_asks_for_the_scopes_with_s256() {
    let url = sign_in::authorize_url("http://localhost:53692/cloudflare", "st", "ch");
    assert!(url.starts_with("https://dash.cloudflare.com/oauth2/auth?response_type=code&client_id="));
    assert!(url.contains("&redirect_uri=http%3A%2F%2Flocalhost%3A53692%2Fcloudflare&scope=workers-scripts.admin%20offline_access&"));
    assert!(url.ends_with("&state=st&code_challenge=ch&code_challenge_method=S256"));
}

#[test]
fn the_token_answer_gives_the_tokens_or_the_reason() {
    let t = sign_in::tokens(&json!({ "access_token": "a", "refresh_token": "r", "expires_in": 3600 })).unwrap();
    assert_eq!(t, sign_in::Tokens { access: "a".into(), refresh: "r".into(), expires_in: 3600 });
    let refused = sign_in::tokens(&json!({ "error": "invalid_grant", "error_description": "The code expired." }));
    assert_eq!(refused, Err("Cloudflare did not sign you in: The code expired.".into()));
}

#[test]
fn only_a_refused_refresh_token_needs_a_new_sign_in() {
    assert!(sign_in::is_refused(&json!({ "error": "invalid_grant" })));
    assert!(!sign_in::is_refused(&json!({ "error": "temporarily_unavailable" })));
    assert!(!sign_in::is_refused(&json!({ "access_token": "a" })));
}

#[test]
fn a_failed_update_waits_twice_as_long_each_time_up_to_an_hour() {
    assert_eq!(next_retry(FIRST_RETRY), Duration::from_secs(60));
    assert_eq!(next_retry(Duration::from_secs(2000)), LONGEST_RETRY);
    assert_eq!(next_retry(LONGEST_RETRY), LONGEST_RETRY);
}

fn worker() -> Worker {
    let assets = BTreeMap::from([("/index.html".to_string(), "aGk=".to_string()), ("/icon.png".to_string(), "AAECAw==".to_string())]);
    Worker { worker: "export default {}".into(), assets }
}

#[test]
fn the_manifest_names_each_file_by_a_32_digit_hash_and_its_size() {
    let manifest = deploy::manifest(&worker());
    assert_eq!(manifest["/index.html"]["size"], 2);
    assert_eq!(manifest["/icon.png"]["size"], 4);
    let hash = manifest["/index.html"]["hash"].as_str().unwrap();
    assert_eq!(hash.len(), 32);
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(deploy::asset_hash("/a.html", "aGk="), deploy::asset_hash("/a.js", "aGk="));
    assert_eq!((deploy::mime("/loader/x.js"), deploy::mime("/i.png"), deploy::mime("/index.html")), ("application/javascript", "image/png", "text/html"));
}

#[test]
fn the_first_deploy_makes_the_durable_object_class_and_later_ones_do_not() {
    let first = deploy::metadata("room", "jwt", None);
    assert_eq!(first["migrations"], json!({ "new_tag": "v1", "steps": [{ "new_sqlite_classes": ["RoomObject"] }] }));
    assert_eq!(first["bindings"][2], json!({ "type": "plain_text", "name": "OWNER_ROOM", "text": "room" }));
    assert_eq!(first["assets"]["jwt"], "jwt");
    assert!(deploy::metadata("room", "jwt", Some("v1")).get("migrations").is_none());
}

#[test]
fn the_server_pages_reach_the_owners_room_on_the_owners_relay_only() {
    let metadata = deploy::server_pages_metadata("room", "https://harness-relay.x.workers.dev", "jwt");
    assert_eq!(metadata["bindings"][1], json!({ "type": "plain_text", "name": "OWNER_ROOM", "text": "room" }));
    assert_eq!(metadata["bindings"][2], json!({ "type": "plain_text", "name": "RELAY_ORIGIN", "text": "https://harness-relay.x.workers.dev" }));
    assert!(metadata.get("migrations").is_none());
}

#[test]
fn a_relay_set_up_before_servers_opened_on_phones_has_no_address_for_them_until_deployed_again() {
    let saved: Saved = serde_json::from_value(json!({ "origin": "https://harness-relay.x.workers.dev", "accountId": "a", "accountName": "Will", "bundle": "h", "expiresAt": 0 })).unwrap();
    let dev = || Some("http://localhost:8791".to_string());
    assert_eq!(server_pages_origin_of(Some(saved.clone()), dev()), None);
    // Its sign-in may not create that worker; a new sign-in may, and one that has the worker needs no other.
    assert!(saved.cannot_create_server_pages());
    assert!(!Saved { scopes: SCOPES.into(), ..saved.clone() }.cannot_create_server_pages());
    assert!(!Saved { server_pages_origin: Some("https://harness-server-pages.x.workers.dev".into()), ..saved }.cannot_create_server_pages());
    assert_eq!(server_pages_origin_of(None, dev()), dev());
}

#[test]
fn a_new_subdomain_comes_from_the_account_id() {
    assert_eq!(deploy::new_subdomain("ABCdef0123456789"), "harness-abcdef01");
}

#[test]
fn the_own_relay_is_saved_and_read_back_and_absent_until_set_up() {
    let c = db::open(":memory:").unwrap();
    assert_eq!(origin(&c), None);
    let saved = Saved { origin: "https://harness-relay.x.workers.dev".into(), server_pages_origin: None, account_id: "a".into(), account_name: "Will".into(), bundle: "h".into(), expires_at: 0, scopes: SCOPES.into() };
    save(&c, &saved).unwrap();
    assert_eq!(read(&c).unwrap(), Some(saved.clone()));
    assert_eq!(origin(&c), Some(saved.origin));
    assert_eq!(status(&c).account.as_deref(), Some("Will"));
}

#[test]
fn a_token_is_renewed_within_five_minutes_of_running_out() {
    assert!(!needs_renewal(0, 1000));
    assert!(!needs_renewal(1000 + MARGIN + 1, 1000));
    assert!(needs_renewal(1000 + MARGIN - 1, 1000));
}
