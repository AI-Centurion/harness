//! The GitHub App a run's access comes from. Its private key stays in this Mac's Keychain; each run is sent only an
//! installation token for its own repository, which GitHub ends after an hour.

use std::io::Write;
use std::process::{Command, Stdio};

use ct_codecs::{Base64, Decoder, Encoder};
use harness_core::accounts;
use openssl::hash::MessageDigest;
use openssl::pkey::PKey;
use openssl::sign::Signer;
use rusqlite::Connection;
use serde_json::{json, Value};

use crate::db;
use crate::remote::b64url;

/// The settings key of the App's id.
pub(crate) const APP_ID: &str = "github_app_id";
/// GitHub refuses a sign-in that lasts longer than ten minutes, or that its clock says is from the future.
const SIGNED_BEFORE: u64 = 60;
const SIGNED_FOR: u64 = 540;

/// Saves the App's id and its private key, the `.pem` file GitHub gives, once the key reads as one.
pub(crate) fn save_app(c: &Connection, app_id: &str, pem: &str) -> Result<(), String> {
    let app_id = app_id.trim();
    if app_id.is_empty() || !app_id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '.') {
        return Err("That is not a GitHub App ID.".into());
    }
    // Kept without its lines, which the Keychain cannot take.
    let der = PKey::private_key_from_pem(pem.as_bytes())
        .and_then(|key| key.private_key_to_der())
        .map_err(|_| "That file is not the App's private key (.pem).")?;
    accounts::save_github_app_key(&Base64::encode_to_string(der).map_err(|e| e.to_string())?)?;
    db::set_setting(c, APP_ID, app_id)
}

pub(crate) fn forget_app(c: &Connection) -> Result<(), String> {
    accounts::delete_github_app_key()?;
    db::set_setting(c, APP_ID, "")
}

/// The id of the App set up on this Mac; None when there is none.
pub(crate) fn app_id(c: &Connection) -> Result<Option<String>, String> {
    Ok(db::get_setting(c, APP_ID)?.filter(|id| !id.is_empty()))
}

/// A new token that can reach repository `owner/name` and no other.
pub(crate) fn repository_token(app_id: &str, repository: &str, now: u64) -> Result<String, String> {
    let saved = accounts::github_app_key()?.ok_or("The GitHub App's private key is not in the Keychain.")?;
    let sign_in = sign_in_token(app_id, &Base64::decode_to_vec(saved, None).map_err(|e| e.to_string())?, now)?;
    let installation = github(Some(&sign_in), &format!("/repos/{repository}/installation"), None)?;
    let id = installation["id"].as_u64().ok_or("The GitHub App is not installed on this repository.")?;
    let name = repository.rsplit('/').next().unwrap_or_default();
    let asked = json!({ "repositories": [name] }).to_string();
    let answer = github(Some(&sign_in), &format!("/app/installations/{id}/access_tokens"), Some(&asked))?;
    answer["token"].as_str().map(str::to_string).ok_or_else(|| "GitHub gave no access token.".into())
}

/// The JSON Web Token the App signs in to GitHub with, signed with its key `der`.
pub(super) fn sign_in_token(app_id: &str, der: &[u8], now: u64) -> Result<String, String> {
    let header = json!({ "alg": "RS256", "typ": "JWT" }).to_string();
    let claims = json!({ "iat": now - SIGNED_BEFORE, "exp": now + SIGNED_FOR, "iss": app_id }).to_string();
    let signed = format!("{}.{}", b64url(header.as_bytes()), b64url(claims.as_bytes()));
    let signature = PKey::private_key_from_der(der)
        .and_then(|key| Signer::new(MessageDigest::sha256(), &key)?.sign_oneshot_to_vec(signed.as_bytes()))
        .map_err(|e| e.to_string())?;
    Ok(format!("{signed}.{}", b64url(&signature)))
}

/// GitHub's answer to a GET of `path`, or a POST of `body` to it. curl takes it all on stdin, so no sign-in or
/// one-time code is on a command line.
pub(super) fn github(sign_in: Option<&str>, path: &str, body: Option<&str>) -> Result<Value, String> {
    let quote = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let mut config = format!(
        "url = {}\nproto = \"=https\"\nmax-time = 20\nsilent\nheader = \"Accept: application/vnd.github+json\"\nheader = \"User-Agent: Harness\"\n",
        quote(&format!("https://api.github.com{path}")),
    );
    if let Some(sign_in) = sign_in {
        config += &format!("header = {}\n", quote(&format!("Authorization: Bearer {sign_in}")));
    }
    if let Some(body) = body {
        config += &format!("data = {}\n", quote(body));
    }
    let failed = |e: std::io::Error| format!("Could not run curl: {e}");
    let mut child = Command::new("/usr/bin/curl")
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(failed)?;
    child.stdin.take().map(|mut s| s.write_all(config.as_bytes())).transpose().map_err(failed)?;
    let out = child.wait_with_output().map_err(failed)?;
    let answer: Value = serde_json::from_slice(&out.stdout).map_err(|_| "GitHub could not be reached.")?;
    match answer["message"].as_str() {
        Some(message) => Err(format!("GitHub refused the GitHub App: {message}")),
        None => Ok(answer),
    }
}
