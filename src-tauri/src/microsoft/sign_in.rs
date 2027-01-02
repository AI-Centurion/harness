//! Signing in and out. A sign-in opens Microsoft's page in the browser and waits for Microsoft to send the browser back.
//! Harness signs in as a public client, with PKCE and no client secret.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::account::{self, Account, Status};
use super::api::{send, Graph};
use super::{client_id, token, SignIn, AUTHORITY, REDIRECT};
use crate::oauth::{self, callback, pkce};
use crate::{with_db, Db};

/// How long a sign-in waits for the user to answer on Microsoft's page.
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
    let client_id = client_id()?;
    if SIGNING_IN.swap(true, Ordering::SeqCst) {
        return Err("A Microsoft sign-in is already waiting in your browser.".into());
    }
    let _running = Running;
    CANCEL.store(false, Ordering::SeqCst);
    let listener = callback::bind(&REDIRECT)?;
    let redirect = listener.redirect_uri();
    let (state, verifier) = (pkce::random_token()?, pkce::random_token()?);
    let url = consent_page(sign_in, client_id, &redirect, &state, &pkce::challenge(&verifier)?);
    app.opener().open_url(url, None::<&str>).map_err(|e| format!("Could not open the browser: {e}"))?;
    let query = listener.wait(Instant::now() + WAIT, || CANCEL.load(Ordering::SeqCst))?;
    let tokens = token::exchange(sign_in, oauth::code("Microsoft", &query, &state)?, verifier, redirect)?;
    check_scopes(sign_in, &tokens.scopes)?;
    let email = email(&Graph { token: tokens.access.clone(), send: &send })?;
    token::save(sign_in, &tokens)?;
    with_db(db, |c| {
        account::save(c, sign_in, &Account { email })?;
        account::status(c, sign_in)
    })
}

pub fn cancel_sign_in() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Deletes the sign-in's tokens and forgets the account. Microsoft has no way for an app on the user's computer to end a
/// sign-in, so the access stays listed on the account's page at Microsoft until the user removes it there.
pub fn sign_out(sign_in: &SignIn, db: &Db) -> Result<Status, String> {
    token::delete(sign_in)?;
    with_db(db, |c| account::clear(c, sign_in).and_then(|_| account::status(c, sign_in)))
}

/// Microsoft's sign-in page. `select_account` lets the user pick which of their accounts to sign in with.
pub fn consent_page(sign_in: &SignIn, client_id: &str, redirect: &str, state: &str, challenge: &str) -> String {
    let params = [
        ("client_id", client_id),
        ("response_type", "code"),
        ("response_mode", "query"),
        ("scope", &sign_in.scope()),
        ("redirect_uri", redirect),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("prompt", "select_account"),
    ];
    oauth::authorize_url(&format!("{AUTHORITY}/authorize"), &params)
}

/// An organization can give an app fewer permissions than it asks for. Microsoft names Graph's permissions either alone
/// or after Graph's address, in any case.
pub fn check_scopes(sign_in: &SignIn, granted: &[String]) -> Result<(), String> {
    let has = |scope: &str| granted.iter().any(|g| g.rsplit('/').next().is_some_and(|g| g.eq_ignore_ascii_case(scope)));
    let missing: Vec<&str> = sign_in.scopes.iter().filter(|(scope, _)| !has(scope)).map(|(_, name)| *name).collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!("Microsoft did not give Harness access to your {}. Your organization's administrator may have to allow Harness.", missing.join(" and ")))
}

/// The signed-in account's address: its mailbox's, or for an account with none, the name it signs in with.
fn email(graph: &Graph) -> Result<String, String> {
    let me = graph.get("/me", &[("$select", "mail,userPrincipalName")])?;
    let address = [&me["mail"], &me["userPrincipalName"]].into_iter().filter_map(Value::as_str).find(|a| !a.is_empty()).map(String::from);
    address.ok_or_else(|| "Microsoft did not say which account signed in.".into())
}
