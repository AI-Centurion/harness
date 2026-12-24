//! Signing in to Cloudflare: its consent page in the browser, with PKCE and no client secret, and the code it sends
//! back traded for an access token and the refresh token that renews it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::api::{self, Body, Request};
use super::{CLIENT_ID, REDIRECT, SCOPES};
use crate::oauth::{self, callback, pkce};

const AUTHORIZE: &str = "https://dash.cloudflare.com/oauth2/auth";
const TOKEN: &str = "https://dash.cloudflare.com/oauth2/token";

/// How long a sign-in waits for the user to answer on Cloudflare's page.
const WAIT: Duration = Duration::from_secs(5 * 60);

static SIGNING_IN: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Debug, PartialEq)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    /// Seconds until `access` runs out.
    pub expires_in: i64,
}

/// Clears SIGNING_IN when the sign-in ends, however it ends.
pub struct Running;
impl Drop for Running {
    fn drop(&mut self) {
        SIGNING_IN.store(false, Ordering::SeqCst);
    }
}

/// Marks a sign-in as running until the guard drops; an error while another runs.
pub fn start() -> Result<Running, String> {
    if SIGNING_IN.swap(true, Ordering::SeqCst) {
        return Err("A Cloudflare sign-in is already waiting in your browser.".into());
    }
    CANCEL.store(false, Ordering::SeqCst);
    Ok(Running)
}

pub fn signing_in() -> bool {
    SIGNING_IN.load(Ordering::SeqCst)
}

/// Stops a sign-in that is waiting for the browser.
pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Opens Cloudflare's consent page and waits for the browser to come back; the tokens.
pub fn sign_in(app: &AppHandle) -> Result<Tokens, String> {
    let listener = callback::bind(&REDIRECT)?;
    let redirect = listener.redirect_uri();
    let (state, verifier) = (pkce::random_token()?, pkce::random_token()?);
    let url = authorize_url(&redirect, &state, &pkce::challenge(&verifier)?);
    app.opener().open_url(url, None::<&str>).map_err(|e| format!("Could not open the browser: {e}"))?;
    let query = listener.wait(Instant::now() + WAIT, || CANCEL.load(Ordering::SeqCst))?;
    let code = oauth::code("Cloudflare", &query, &state)?;
    let fields = [("grant_type", "authorization_code"), ("client_id", CLIENT_ID), ("code", &code), ("code_verifier", &verifier), ("redirect_uri", &redirect)];
    tokens(&ask(&fields)?)
}

/// A new access token from the refresh token; None when Cloudflare no longer takes it, so only a new sign-in helps.
pub fn refresh(refresh_token: &str) -> Result<Option<Tokens>, String> {
    let answer = ask(&[("grant_type", "refresh_token"), ("client_id", CLIENT_ID), ("refresh_token", refresh_token)])?;
    if is_refused(&answer) {
        return Ok(None);
    }
    tokens(&answer).map(Some)
}

/// Whether the token endpoint's answer says the refresh token ran out or was revoked (RFC 6749, 5.2).
pub fn is_refused(answer: &Value) -> bool {
    answer["error"] == "invalid_grant"
}

/// Cloudflare's consent page for the scopes the relay needs, with the PKCE challenge.
pub fn authorize_url(redirect: &str, state: &str, challenge: &str) -> String {
    let params = [
        ("response_type", "code"),
        ("client_id", CLIENT_ID),
        ("redirect_uri", redirect),
        ("scope", SCOPES),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
    ];
    oauth::authorize_url(AUTHORIZE, &params)
}

fn ask(fields: &[(&str, &str)]) -> Result<Value, String> {
    let request = Request { method: "POST", url: TOKEN.into(), token: "", headers: &[], body: Body::Form(fields) };
    api::send(&request)
}

/// The tokens in the token endpoint's answer, or the error it gave.
pub fn tokens(v: &Value) -> Result<Tokens, String> {
    let access = v["access_token"].as_str().unwrap_or_default();
    if access.is_empty() {
        let reason = [&v["error_description"], &v["error"]].into_iter().find_map(Value::as_str).unwrap_or("no reason given");
        return Err(format!("Cloudflare did not sign you in: {reason}"));
    }
    Ok(Tokens {
        access: access.into(),
        refresh: v["refresh_token"].as_str().unwrap_or_default().into(),
        expires_in: v["expires_in"].as_i64().unwrap_or(0),
    })
}
