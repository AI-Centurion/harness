use std::path::Path;

use openssl::hash::MessageDigest;
use openssl::pkey::PKey;
use openssl::rsa::Rsa;
use openssl::sign::Verifier;

use super::*;
use crate::remote::from_b64url;

#[test]
fn the_app_signs_in_with_a_token_its_public_key_verifies() {
    let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
    let token = super::app::sign_in_token("123", &key.private_key_to_der().unwrap(), 1_000).unwrap();
    let (signed, signature) = token.rsplit_once('.').unwrap();
    let claims: serde_json::Value = serde_json::from_slice(&from_b64url(signed.split_once('.').unwrap().1).unwrap()).unwrap();
    assert_eq!(claims, serde_json::json!({ "iat": 940, "exp": 1540, "iss": "123" }));
    let mut verifier = Verifier::new(MessageDigest::sha256(), &key).unwrap();
    assert!(verifier.verify_oneshot(&from_b64url(signature).unwrap(), signed.as_bytes()).unwrap());
}

#[test]
fn a_listed_run_is_matched_by_the_id_in_its_title() {
    let run = WorkflowRun { display_title: "Claude worker abc".into(), status: "completed".into(), url: String::new() };
    assert!(run.is_run("abc") && !run.is_run("ab") && run.is_over());
    assert!(!has_workflow(Path::new("/nonexistent")));
}

#[test]
fn the_manifest_asks_for_a_private_app_with_no_webhook() {
    let manifest = super::manifest::manifest("a1B2_-", "http://localhost:1/github-app");
    assert!(manifest["name"].as_str().unwrap().len() <= 34);
    assert_eq!(manifest["public"], false);
    assert_eq!(manifest["redirect_url"], "http://localhost:1/github-app");
    assert_eq!(manifest["default_permissions"], serde_json::json!({ "contents": "write", "pull_requests": "write", "actions": "read", "checks": "read" }));
    assert!(manifest.get("hook_attributes").is_none());
}

#[test]
fn the_start_page_sends_the_manifest_to_the_owners_page() {
    let manifest = serde_json::json!({ "name": "a\"<&" });
    let page = super::manifest::start_page(None, "st", &manifest);
    assert!(page.contains("action=\"https://github.com/settings/apps/new?state=st\""));
    assert!(page.contains("value=\"{&quot;name&quot;:&quot;a\\&quot;&lt;&amp;&quot;}\""));
    assert!(super::manifest::start_page(Some("acme"), "st", &manifest).contains("\"https://github.com/organizations/acme/settings/apps/new?state=st\""));
}

#[test]
fn a_code_is_taken_only_with_this_creations_state() {
    let query = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    assert_eq!(super::manifest::code(&query(&[("code", "c"), ("state", "s")]), "s"), Ok("c".into()));
    assert!(super::manifest::code(&query(&[("code", "c"), ("state", "other")]), "s").unwrap_err().contains("did not belong"));
    assert!(super::manifest::code(&query(&[("code", "c")]), "s").is_err());
    assert!(super::manifest::code(&query(&[("state", "s")]), "s").unwrap_err().contains("without a code"));
}

#[test]
fn an_answer_that_cannot_be_read_is_not_quoted() {
    let created = super::manifest::created_app(serde_json::json!({ "id": 7, "slug": "harness", "pem": "key", "client_secret": "x" })).ok().unwrap();
    assert_eq!((created.id, created.slug.as_str(), created.pem.as_str()), (7, "harness", "key"));
    let error = super::manifest::created_app(serde_json::json!({ "id": "hidden", "slug": "harness", "pem": "key" })).err().unwrap();
    assert!(!error.contains("hidden"));
}

#[test]
fn a_repository_is_listed_once_as_one_whose_token_harness_replaces() {
    let c = harness_core::db::open(":memory:").unwrap();
    assert!(super::claude_token::replaced(&c).unwrap().is_empty());
    for repository in ["acme/app", "acme/site", "acme/app"] {
        replace_token(&c, repository).unwrap();
    }
    assert_eq!(super::claude_token::replaced(&c).unwrap(), ["acme/app", "acme/site"]);
}
