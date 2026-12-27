//! The relay on the owner's own Cloudflare account. Settings
//! signs in to Cloudflare (sign_in.rs) and deploys the relay there, and the worker phones open servers at (deploy.rs), serving this Mac's room only. Its
//! addresses go in the settings table and the Cloudflare tokens in the Keychain. When an app update carries a
//! different relay, the app deploys it again as it starts, and tries again until it succeeds. Moving to another account changes every link to this
//! Mac, so phones pair again.

mod api;
mod deploy;
mod sign_in;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::*;
use crate::oauth::{callback::Redirect, keychain::Keychain};

/// The Harness OAuth client registered with Cloudflare. Not a secret: every sign-in link carries it.
const CLIENT_ID: &str = "59aa90f3988e01fde037d4fc97ba1dac";

/// The localhost ports registered as redirect URLs of the OAuth client, tried in order until one is free.
const PORTS: [u16; 3] = [53692, 53693, 53694];
static REDIRECT: Redirect = Redirect { service: "Cloudflare", activity: "sign-in", ports: &PORTS, path: "/cloudflare" };

/// Workers Admin, for creating the workers and deploying them with their Durable Object and workers.dev addresses, and
/// a refresh token so updates deploy without a new sign-in. Workers Editor only changes workers that exist.
/// Cloudflare's own clients take scope names like `workers_scripts:write`; a registered client takes only the dot names
/// its page lists.
const SCOPES: &str = "workers-scripts.admin offline_access";

/// A dev build keeps its tokens apart from the installed app's, as it keeps its settings apart.
const KEYCHAIN: Keychain = Keychain { item: if cfg!(debug_assertions) { "Harness Cloudflare (dev)" } else { "Harness Cloudflare" }, service: "Cloudflare" };
const ACCESS: &str = "access";
const REFRESH: &str = "refresh";

/// Key in the `settings` table: the own relay, as `Saved` in JSON. Absent until it is set up.
const KEY: &str = "own_relay";

/// Renew the access token this long before it runs out, in seconds.
const MARGIN: i64 = 5 * 60;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    origin: String,
    /// The address phones open servers at. Absent until this Mac has deployed the worker there.
    #[serde(default)]
    server_pages_origin: Option<String>,
    account_id: String,
    account_name: String,
    /// The hash of the relay bundle last deployed (deploy.rs `bundle`).
    bundle: String,
    /// When the access token runs out, in seconds since 1970; 0 when it does not.
    expires_at: i64,
    /// The `SCOPES` the sign-in asked for. Empty for one from when Harness asked for Workers Editor.
    #[serde(default)]
    scopes: String,
}

impl Saved {
    /// Whether the worker phones open servers at is still to be created and the sign-in may not create one.
    fn cannot_create_server_pages(&self) -> bool {
        self.server_pages_origin.is_none() && self.scopes != SCOPES
    }
}

/// What Settings shows about the own relay.
#[derive(Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// The Cloudflare account it is on, once it is set up.
    account: Option<String>,
    signing_in: bool,
    /// Why the last update of the deployed relay failed.
    error: Option<String>,
    /// Whether it failed because Cloudflare no longer takes the saved sign-in, or the sign-in lacks a permission, so trying
    /// again does not help.
    sign_in_needed: bool,
}

/// Why an update of the relay failed.
#[derive(Debug, Clone, PartialEq)]
struct UpdateError {
    message: String,
    sign_in_needed: bool,
}

impl From<String> for UpdateError {
    fn from(message: String) -> Self {
        UpdateError { message, sign_in_needed: false }
    }
}

fn sign_in_needed(message: &str) -> UpdateError {
    UpdateError { message: message.into(), sign_in_needed: true }
}

/// Why the last update failed, until one succeeds.
static UPDATE_ERROR: Mutex<Option<UpdateError>> = Mutex::new(None);

/// Held while the relay is deployed and what was deployed is saved, by one update or set-up at a time.
static DEPLOYING: Mutex<()> = Mutex::new(());

/// The first and the longest wait before a failed update is tried again; each is twice the one before.
const FIRST_RETRY: Duration = Duration::from_secs(30);
const LONGEST_RETRY: Duration = Duration::from_secs(60 * 60);

fn read(c: &Connection) -> Result<Option<Saved>, String> {
    Ok(db::get_setting(c, KEY)?.and_then(|s| serde_json::from_str(&s).ok()))
}

fn save(c: &Connection, saved: &Saved) -> Result<(), String> {
    db::set_setting(c, KEY, &serde_json::to_string(saved).map_err(|e| e.to_string())?)
}

/// The own relay's address, once it is set up.
pub fn origin(c: &Connection) -> Option<String> {
    read(c).ok().flatten().map(|s| s.origin)
}

/// The address phones open servers at, on the second worker. HARNESS_SERVER_PAGES names one run with `wrangler dev`, as
/// HARNESS_RELAY does the relay.
pub fn server_pages_origin(app: &AppHandle) -> Option<String> {
    let saved = with_db(&app.state::<Db>(), read).ok().flatten();
    server_pages_origin_of(saved, std::env::var("HARNESS_SERVER_PAGES").ok())
}

/// The owner's own address, never `dev`'s once the relay is theirs.
fn server_pages_origin_of(saved: Option<Saved>, dev: Option<String>) -> Option<String> {
    saved.map_or(dev, |s| s.server_pages_origin)
}

pub fn status(c: &Connection) -> Status {
    let error = UPDATE_ERROR.lock().ok().and_then(|e| e.clone());
    Status {
        account: read(c).ok().flatten().map(|s| s.account_name),
        signing_in: sign_in::signing_in(),
        sign_in_needed: error.as_ref().is_some_and(|e| e.sign_in_needed),
        error: error.map(|e| e.message),
    }
}

/// Signs in to Cloudflare, deploys the relay to the first account the sign-in reaches and moves this Mac's link to it.
pub fn set_up(app: &AppHandle) -> Result<(), String> {
    let _running = sign_in::start()?;
    let tokens = sign_in::sign_in(app)?;
    let _deploying = DEPLOYING.lock().unwrap_or_else(|e| e.into_inner());
    save_tokens(&tokens)?;
    let account = deploy::account(&tokens.access)?;
    let (bundle, hash) = deploy::bundle(app)?;
    let deployed = deploy::deploy(&tokens.access, &account.id, &keys(app)?.room, &bundle)?;
    let saved = Saved { origin: deployed.relay, server_pages_origin: Some(deployed.server_pages), account_id: account.id, account_name: account.name, bundle: hash, expires_at: expires_at(tokens.expires_in), scopes: SCOPES.into() };
    with_db(&app.state::<Db>(), |c| save(c, &saved))?;
    set_update_error(None);
    moved(app);
    Ok(())
}

/// Stops a sign-in that is waiting for the browser.
pub fn cancel_sign_in() {
    sign_in::cancel();
}

/// Deploys the relay this app carries, in the background, when the own relay runs another one, trying until it succeeds.
pub fn update(app: AppHandle) {
    std::thread::spawn(move || {
        let mut wait = FIRST_RETRY;
        while let Err(e) = redeploy(&app) {
            eprintln!("own relay update failed: {}", e.message);
            set_update_error(Some(e));
            std::thread::sleep(wait);
            wait = next_retry(wait);
        }
    });
}

fn next_retry(wait: Duration) -> Duration {
    (wait * 2).min(LONGEST_RETRY)
}

fn redeploy(app: &AppHandle) -> Result<(), UpdateError> {
    let _deploying = DEPLOYING.lock().unwrap_or_else(|e| e.into_inner());
    let db = app.state::<Db>();
    let Some(mut saved) = with_db(&db, read)? else { return Ok(()) };
    let (bundle, hash) = deploy::bundle(app)?;
    if saved.bundle == hash {
        return Ok(());
    }
    let token = access_token(&mut saved)?;
    let deployed = match deploy::deploy(&token, &saved.account_id, &keys(app)?.room, &bundle) {
        Ok(deployed) => deployed,
        Err(e) => {
            // In case Cloudflare no longer takes the token: the next try renews it first.
            saved.expires_at = 1;
            with_db(&db, |c| save(c, &saved))?;
            if saved.cannot_create_server_pages() {
                return Err(sign_in_needed("Harness needs one more Cloudflare permission, to set up the address your phone opens servers at. Sign in again to give it."));
            }
            return Err(format!("Your relay on Cloudflare could not be updated: {e}").into());
        }
    };
    saved.server_pages_origin = Some(deployed.server_pages);
    saved.bundle = hash;
    with_db(&db, |c| save(c, &saved))?;
    set_update_error(None);
    Ok(())
}

/// The access token, renewed first when it is about to run out; `saved` takes the new expiry.
fn access_token(saved: &mut Saved) -> Result<String, UpdateError> {
    if !needs_renewal(saved.expires_at, now()) {
        if let Some(token) = KEYCHAIN.read(ACCESS) {
            return Ok(token);
        }
    }
    let refresh = KEYCHAIN.read(REFRESH).ok_or_else(|| sign_in_needed("The Cloudflare sign-in is not in the Keychain."))?;
    let tokens = sign_in::refresh(&refresh)?.ok_or_else(|| sign_in_needed("Cloudflare no longer accepts the saved sign-in."))?;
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

fn set_update_error(error: Option<UpdateError>) {
    if let Ok(mut e) = UPDATE_ERROR.lock() {
        *e = error;
    }
}

/// Closes every tunnel and makes the link connect to the relay now in use.
fn moved(app: &AppHandle) {
    let remote = app.state::<Remote>();
    remote.cut_off();
    connecting_anew(app);
    remote.moved.send_replace(());
}

#[cfg(test)]
mod tests;
