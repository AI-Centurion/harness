//! Signing in and out. A sign-in opens Microsoft's page in the browser and waits for Microsoft to send the browser back.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::account::{self, Account};
use super::token::{self, Tokens};
use super::{client_id, refusals, SignIn, ACCESS, AUTHORITY, REDIRECT, REFRESH};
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

pub fn sign_in(sign_in: &SignIn, app: &AppHandle, db: &Db) -> Result<Account, String> {
    // Before the browser opens, since no sign-in can finish without it.
    let client = client_id()?;
    if SIGNING_IN.swap(true, Ordering::SeqCst) {
        return Err("A Microsoft sign-in is already waiting in your browser.".into());
    }
    let _running = Running;
    CANCEL.store(false, Ordering::SeqCst);
    let listener = callback::bind(&REDIRECT)?;
    let redirect = listener.redirect_uri();
    let (state, verifier) = (pkce::random_token()?, pkce::random_token()?);
    let url = consent_page(sign_in, client, &redirect, &state, &pkce::challenge(&verifier)?);
    app.opener().open_url(url, None::<&str>).map_err(|e| format!("Could not open the browser: {e}"))?;
    let query = listener.wait(Instant::now() + WAIT, || CANCEL.load(Ordering::SeqCst))?;
    let tokens = token::exchange(sign_in, code(&query, &state)?, verifier, redirect)?;
    check_scopes(sign_in, &tokens.scopes)?;
    let account = account_of(&tokens)?;
    token::save(sign_in, &tokens)?;
    with_db(db, |c| account::save(c, sign_in, &account))?;
    Ok(account)
}

pub fn cancel_sign_in() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Deletes the sign-in's tokens and forgets the account. Microsoft has no way to take back one app's sign-in alone, so
/// Harness stays in the account's list of apps until the user removes it there.
pub fn sign_out(sign_in: &SignIn, db: &Db) -> Result<(), String> {
    sign_in.keychain.delete(ACCESS)?;
    sign_in.keychain.delete(REFRESH)?;
    with_db(db, |c| account::clear(c, sign_in))
}

/// Microsoft's sign-in page, where the user picks an account each time.
pub fn consent_page(sign_in: &SignIn, client: &str, redirect: &str, state: &str, challenge: &str) -> String {
    let params = [
        ("client_id", client),
        ("response_type", "code"),
        ("response_mode", "query"),
        ("scope", &token::scope_list(sign_in)),
        ("redirect_uri", redirect),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("prompt", "select_account"),
    ];
    oauth::authorize_url(&format!("{AUTHORITY}/authorize"), &params)
}

/// The code in Microsoft's answer, once its state is this sign-in's; a refusal as a sentence for the settings page.
pub fn code(query: &HashMap<String, String>, state: &str) -> Result<String, String> {
    let field = |name: &str| query.get(name).map(String::as_str).unwrap_or_default();
    if field("state") == state && !field("error").is_empty() {
        return Err(refusals::explain(field("error"), field("error_description"), field("error_subcode")));
    }
    oauth::code("Microsoft", query, state)
}

/// An organization can leave out a permission it does not allow.
pub fn check_scopes(sign_in: &SignIn, granted: &[String]) -> Result<(), String> {
    let missing: Vec<&str> = sign_in.scopes.iter().filter(|(scope, _)| !granted.iter().any(|g| g.eq_ignore_ascii_case(scope))).map(|(_, name)| *name).collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!("Microsoft did not give Harness access to your {}. {}", missing.join(" and "), refusals::ADMINISTRATOR_MESSAGE))
}

fn account_of(tokens: &Tokens) -> Result<Account, String> {
    let identity = tokens.identity.as_ref().ok_or("Microsoft did not say which account signed in.")?;
    Ok(Account {
        name: identity.name.clone(),
        address: identity.address.clone(),
        user_id: identity.user_id.clone(),
        tenant_id: identity.tenant_id.clone(),
        expires_at: token::now() + tokens.expires_in,
    })
}
