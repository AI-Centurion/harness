//! Signing in and out. A sign-in opens Slack's consent page in the browser, waits for Slack to send the browser back
//! to the localhost listener, trades the code for tokens, saves them and returns what the Slack tab shows.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::store::{self, Status, Workspace};
use super::{api, callback, keychain, pkce, CLIENT_ID, USER_SCOPES};
use crate::{with_db, Db};

/// How long a sign-in waits for the user to answer on Slack's page.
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

pub fn sign_in(app: &AppHandle, db: &Db) -> Result<Status, String> {
    if SIGNING_IN.swap(true, Ordering::SeqCst) {
        return Err("A Slack sign-in is already waiting in your browser.".into());
    }
    let _running = Running;
    CANCEL.store(false, Ordering::SeqCst);
    let listener = callback::bind()?;
    let redirect = listener.redirect_uri();
    let (state, verifier) = (pkce::random_token()?, pkce::random_token()?);
    let url = authorize_url(&redirect, &state, &pkce::challenge(&verifier)?);
    app.opener().open_url(url, None::<&str>).map_err(|e| format!("Could not open the browser: {e}"))?;
    let query = listener.wait(Instant::now() + WAIT, || CANCEL.load(Ordering::SeqCst))?;
    let tokens = api::exchange(&code(&query, &state)?, &verifier, &redirect)?;
    let who = api::auth_test(&tokens.access)?;
    save_tokens(&tokens)?;
    let workspace = workspace(tokens, who);
    with_db(db, |c| store::save(c, &workspace))
}

fn save_tokens(tokens: &api::Tokens) -> Result<(), String> {
    keychain::save(keychain::ACCESS, &tokens.access)?;
    if !tokens.refresh.is_empty() {
        keychain::save(keychain::REFRESH, &tokens.refresh)?;
    }
    Ok(())
}

/// What the Slack tab shows about the sign-in; never a token.
fn workspace(tokens: api::Tokens, who: api::Who) -> Workspace {
    Workspace {
        team_id: tokens.team_id,
        team: tokens.team,
        url: who.url,
        user_id: tokens.user_id,
        user: who.user,
        expires_at: if tokens.expires_in > 0 { now() + tokens.expires_in } else { 0 },
    }
}

/// Stops a sign-in that is waiting for the browser.
pub fn cancel_sign_in() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Revokes the token at Slack, deletes both tokens from the Keychain and forgets the workspace.
pub fn sign_out(db: &Db) -> Result<Status, String> {
    if let Some(token) = keychain::read(keychain::ACCESS) {
        api::revoke(&token);
    }
    keychain::delete(keychain::ACCESS)?;
    keychain::delete(keychain::REFRESH)?;
    with_db(db, store::clear)
}

/// Slack's consent page for the user scopes, with the PKCE challenge.
pub fn authorize_url(redirect: &str, state: &str, challenge: &str) -> String {
    let params = [
        ("client_id", CLIENT_ID),
        ("user_scope", USER_SCOPES),
        ("redirect_uri", redirect),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
    ];
    let query: Vec<String> = params.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect();
    format!("https://slack.com/oauth/v2/authorize?{}", query.join("&"))
}

/// The code in Slack's answer, once its state is this sign-in's.
pub fn code(query: &HashMap<String, String>, state: &str) -> Result<String, String> {
    if query.get("state").map(String::as_str) != Some(state) {
        return Err("Slack's answer did not belong to this sign-in, so it was ignored. Try again.".into());
    }
    match (query.get("code"), query.get("error")) {
        (Some(code), _) if !code.is_empty() => Ok(code.clone()),
        (_, Some(e)) if e == "access_denied" => Err("Slack sign-in was cancelled on Slack's page.".into()),
        (_, Some(e)) => Err(format!("Slack did not sign you in: {e}")),
        _ => Err("Slack sent the browser back without a code.".into()),
    }
}

/// Percent-encodes everything but letters, digits and `-._~`.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
