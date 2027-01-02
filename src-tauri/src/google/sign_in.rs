//! Signing in and out. A sign-in opens Google's page in the browser and waits for Google to send the browser back.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::account::{self, Account, Status};
use super::api::{send, Body, Google, Request};
use super::{token, SignIn, ACCESS, CLIENT_ID, REDIRECT, REFRESH, SIGN_INS};
use crate::oauth::{self, callback, pkce};
use crate::{with_db, Db};

/// How long a sign-in waits for the user to answer on Google's page.
const WAIT: Duration = Duration::from_secs(5 * 60);

static SIGNING_IN: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Clears SIGNING_IN when the sign-in ends, however it ends.
struct Running;
impl Drop for Running {
    fn drop(&mut self) {
        SIGNING_IN.store(false, Ordering::SeqCst);
    }
}

pub fn sign_in(sign_in: &SignIn, app: &AppHandle, db: &Db) -> Result<Status, String> {
    if CLIENT_ID.is_empty() {
        return Err("Harness is not registered with Google yet, so it cannot sign in.".into());
    }
    if SIGNING_IN.swap(true, Ordering::SeqCst) {
        return Err("A Google sign-in is already waiting in your browser.".into());
    }
    let _running = Running;
    CANCEL.store(false, Ordering::SeqCst);
    let listener = callback::bind(&REDIRECT)?;
    let redirect = listener.redirect_uri();
    let (state, verifier) = (pkce::random_token()?, pkce::random_token()?);
    let url = consent_page(sign_in, &redirect, &state, &pkce::challenge(&verifier)?);
    app.opener().open_url(url, None::<&str>).map_err(|e| format!("Could not open the browser: {e}"))?;
    let query = listener.wait(Instant::now() + WAIT, || CANCEL.load(Ordering::SeqCst))?;
    let tokens = token::exchange(oauth::code("Google", &query, &state)?, verifier, redirect)?;
    check_scopes(sign_in, &tokens.scopes)?;
    let email = email(&Google { token: tokens.access.clone(), send: &send })?;
    token::save(sign_in, &tokens)?;
    with_db(db, |c| {
        account::save(c, sign_in, &Account { email, expires_at: token::now() + tokens.expires_in })?;
        account::status(c, sign_in)
    })
}

pub fn cancel_sign_in() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Revokes the sign-in at Google, deletes its tokens and forgets the account. The Drive copies in projects stay, and
/// are no longer updated. Google would end Harness's other sign-in to the same account too, so while there is one,
/// the access stays at Google and only its tokens here go.
pub fn sign_out(sign_in: &SignIn, db: &Db) -> Result<Status, String> {
    if let Some(token) = sign_in.keychain.read(REFRESH).filter(|_| !with_db(db, |c| shares_account(c, sign_in)).unwrap_or(true)) {
        // Best effort: the user can also remove Harness on Google's page.
        let _ = send(&Request { method: "POST", url: "https://oauth2.googleapis.com/revoke".into(), token: None, body: Body::Form(vec![("token", token)]) });
    }
    sign_in.keychain.delete(ACCESS)?;
    sign_in.keychain.delete(REFRESH)?;
    with_db(db, |c| account::clear(c, sign_in).and_then(|_| account::status(c, sign_in)))
}

/// Whether another of Harness's sign-ins is to the same Google account.
pub fn shares_account(c: &Connection, sign_in: &SignIn) -> Result<bool, String> {
    let Some(own) = account::read(c, sign_in)? else { return Ok(false) };
    for other in SIGN_INS.iter().filter(|s| s.account_key != sign_in.account_key) {
        if account::read(c, other)?.is_some_and(|a| a.email == own.email) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Google's consent page. `access_type=offline` and `prompt=consent` make Google send a refresh token each time.
pub fn consent_page(sign_in: &SignIn, redirect: &str, state: &str, challenge: &str) -> String {
    let scopes: Vec<&str> = sign_in.scopes.iter().map(|(scope, _)| *scope).chain(["openid", "email"]).collect();
    let params = [
        ("client_id", CLIENT_ID),
        ("response_type", "code"),
        ("scope", &scopes.join(" ")),
        ("redirect_uri", redirect),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    oauth::authorize_url("https://accounts.google.com/o/oauth2/v2/auth", &params)
}

/// Google's page has a checkbox for each permission, so one can be missing.
pub fn check_scopes(sign_in: &SignIn, granted: &[String]) -> Result<(), String> {
    let missing: Vec<&str> = sign_in.scopes.iter().filter(|(scope, _)| !granted.iter().any(|g| g == scope)).map(|(_, name)| *name).collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!("Google did not give Harness access to your {}. Sign in again and check every box on Google's page.", missing.join(" and ")))
}

fn email(google: &Google) -> Result<String, String> {
    let who = google.get("https://openidconnect.googleapis.com/v1/userinfo", &[])?;
    who["email"].as_str().map(String::from).ok_or_else(|| "Google did not say which account signed in.".into())
}
