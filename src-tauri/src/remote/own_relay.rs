//! The relay on the owner's own Cloudflare account, in place of the shared one at relay.ai-centurion.io. Settings
//! signs in to Cloudflare (sign_in.rs) and deploys the relay there (deploy.rs), serving this Mac's room only. Its
//! address goes in the settings table and the Cloudflare tokens in the Keychain. When an app update carries a
//! different relay, the app deploys it again as it starts. Moving to another relay changes every link to this Mac,
//! so phones pair again.

mod api;
mod deploy;
mod sign_in;

use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::oauth::{callback::Redirect, keychain::Keychain};

/// The Harness OAuth client registered with Cloudflare. Not a secret: every sign-in link carries it. Settings offers
/// an own relay only once it is set.
const CLIENT_ID: &str = "59aa90f3988e01fde037d4fc97ba1dac";

/// The localhost ports registered as redirect URLs of the OAuth client, tried in order until one is free.
const PORTS: [u16; 3] = [53692, 53693, 53694];
static REDIRECT: Redirect = Redirect { service: "Cloudflare", ports: &PORTS, path: "/cloudflare" };

/// Workers Edit, for deploying the worker with its Durable Object and workers.dev address, and a refresh token so
/// updates deploy without a new sign-in. Cloudflare's own clients take scope names like `workers_scripts:write`; a
/// registered client takes only the dot names its page lists.
const SCOPES: &str = "workers-scripts.edit offline_access";

/// A dev build keeps its tokens apart from the installed app's, as it keeps its settings apart.
const KEYCHAIN: Keychain = Keychain { item: if cfg!(debug_assertions) { "Harness Cloudflare (dev)" } else { "Harness Cloudflare" }, service: "Cloudflare" };
const ACCESS: &str = "access";
const REFRESH: &str = "refresh";

/// Key in the `settings` table: the own relay, as `Saved` in JSON. Absent while the shared relay is used.
const KEY: &str = "own_relay";

/// Renew the access token this long before it runs out, in seconds.
const MARGIN: i64 = 5 * 60;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    origin: String,
    account_id: String,
    account_name: String,
    /// The hash of the relay bundle last deployed (deploy.rs `bundle`).
    bundle: String,
    /// When the access token runs out, in seconds since 1970; 0 when it does not.
    expires_at: i64,
}

/// What Settings shows about the own relay.
#[derive(Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Whether this build can set one up.
    available: bool,
    /// The Cloudflare account it is on, while it is used.
    account: Option<String>,
    signing_in: bool,
    /// Why the last update of the deployed relay failed.
    error: Option<String>,
}

/// Why the last update failed, until one succeeds.
static UPDATE_ERROR: Mutex<Option<String>> = Mutex::new(None);

fn read(c: &Connection) -> Result<Option<Saved>, String> {
    Ok(db::get_setting(c, KEY)?.and_then(|s| serde_json::from_str(&s).ok()))
}

fn save(c: &Connection, saved: &Saved) -> Result<(), String> {
    db::set_setting(c, KEY, &serde_json::to_string(saved).map_err(|e| e.to_string())?)
}

fn forget(c: &Connection) -> Result<(), String> {
    c.execute("DELETE FROM settings WHERE key = ?1", [KEY]).map(drop).map_err(|e| e.to_string())
}

/// The own relay's address, while it is used.
pub fn origin(c: &Connection) -> Option<String> {
    read(c).ok().flatten().map(|s| s.origin)
}

pub fn status(c: &Connection) -> Status {
    Status {
        available: !CLIENT_ID.is_empty(),
        account: read(c).ok().flatten().map(|s| s.account_name),
        signing_in: sign_in::signing_in(),
        error: UPDATE_ERROR.lock().ok().and_then(|e| e.clone()),
    }
}

/// Signs in to Cloudflare, deploys the relay to the first account the sign-in reaches and moves this Mac's link to it.
pub fn set_up(app: &AppHandle) -> Result<(), String> {
    if CLIENT_ID.is_empty() {
        return Err("This build of Harness has no Cloudflare sign-in.".into());
    }
    let _running = sign_in::start()?;
    let tokens = sign_in::sign_in(app)?;
    save_tokens(&tokens)?;
    let account = deploy::account(&tokens.access)?;
    let (bundle, hash) = deploy::bundle(app)?;
    let origin = deploy::deploy(&tokens.access, &account.id, &keys(app)?.room, &bundle)?;
    let saved = Saved { origin, account_id: account.id, account_name: account.name, bundle: hash, expires_at: expires_at(tokens.expires_in) };
    with_db(&app.state::<Db>(), |c| save(c, &saved))?;
    set_update_error(None);
    moved(app);
    Ok(())
}

/// Stops a sign-in that is waiting for the browser.
pub fn cancel_sign_in() {
    sign_in::cancel();
}

/// Goes back to the shared relay and forgets the Cloudflare tokens. The worker stays in the owner's account.
pub fn use_shared(app: &AppHandle) -> Result<(), String> {
    with_db(&app.state::<Db>(), forget)?;
    KEYCHAIN.delete(ACCESS)?;
    KEYCHAIN.delete(REFRESH)?;
    set_update_error(None);
    moved(app);
    Ok(())
}

/// Deploys the relay this app carries, in the background, when the own relay runs another one.
pub fn update(app: AppHandle) {
    std::thread::spawn(move || {
        if let Err(e) = redeploy(&app) {
            eprintln!("own relay update failed: {e}");
            set_update_error(Some(e));
        }
    });
}

fn redeploy(app: &AppHandle) -> Result<(), String> {
    let db = app.state::<Db>();
    let Some(mut saved) = with_db(&db, read)? else { return Ok(()) };
    let (bundle, hash) = deploy::bundle(app)?;
    if saved.bundle == hash {
        return Ok(());
    }
    let token = access_token(&mut saved)?;
    deploy::deploy(&token, &saved.account_id, &keys(app)?.room, &bundle)
        .map_err(|e| format!("Your relay on Cloudflare could not be updated: {e}"))?;
    saved.bundle = hash;
    with_db(&db, |c| save(c, &saved))?;
    set_update_error(None);
    Ok(())
}

/// The access token, renewed first when it is about to run out; `saved` takes the new expiry.
fn access_token(saved: &mut Saved) -> Result<String, String> {
    const SIGN_IN_AGAIN: &str = "Set up your own relay again in Settings to sign in to Cloudflare.";
    if !needs_renewal(saved.expires_at, now()) {
        return KEYCHAIN.read(ACCESS).ok_or_else(|| format!("The Cloudflare token is not in the Keychain. {SIGN_IN_AGAIN}"));
    }
    let refresh = KEYCHAIN.read(REFRESH).ok_or_else(|| format!("The Cloudflare sign-in ran out. {SIGN_IN_AGAIN}"))?;
    let tokens = sign_in::refresh(&refresh).map_err(|e| format!("{e}. {SIGN_IN_AGAIN}"))?;
    save_tokens(&tokens)?;
    saved.expires_at = expires_at(tokens.expires_in);
    Ok(tokens.access)
}

/// Keeps both tokens in the Keychain; a refresh token Cloudflare did not send keeps the one there.
fn save_tokens(tokens: &sign_in::Tokens) -> Result<(), String> {
    KEYCHAIN.save(ACCESS, &tokens.access)?;
    if !tokens.refresh.is_empty() {
        KEYCHAIN.save(REFRESH, &tokens.refresh)?;
    }
    Ok(())
}

fn needs_renewal(expires_at: i64, now: i64) -> bool {
    expires_at > 0 && expires_at - now < MARGIN
}

fn expires_at(expires_in: i64) -> i64 {
    if expires_in > 0 { now() + expires_in } else { 0 }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn set_update_error(error: Option<String>) {
    if let Ok(mut e) = UPDATE_ERROR.lock() {
        *e = error;
    }
}

/// Closes every tunnel and makes the link connect to the relay now in use.
fn moved(app: &AppHandle) {
    let remote = app.state::<Remote>();
    remote.cut_off();
    remote.moved.send_replace(());
}

#[cfg(test)]
mod tests;
