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
    let run = WorkflowRun { display_title: "Claude worker abc".into(), status: "completed".into(), database_id: 1, url: String::new() };
    assert!(run.is_run("abc") && !run.is_run("ab") && run.is_over());
    assert!(!has_workflow(Path::new("/nonexistent")));
}
