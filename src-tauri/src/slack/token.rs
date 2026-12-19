//! The user token for each call: from the Keychain, renewed first when it runs out within five minutes. Slack's
//! refresh tokens rotate, so each renewal saves both new tokens.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::store::{self, Workspace};
use super::{api, keychain};
use crate::{with_db, Db};

/// Renew this long before the token runs out, in seconds.
const MARGIN: i64 = 5 * 60;

/// One renewal at a time: a second would send a refresh token the first has already used up.
static RENEWING: Mutex<()> = Mutex::new(());

/// The user token, renewed when it is about to run out; an error when signed out.
pub fn access(db: &Db) -> Result<String, String> {
    let _one = RENEWING.lock().unwrap_or_else(|e| e.into_inner());
    let workspace = with_db(db, store::status)?
        .workspace
        .ok_or("Not signed in to Slack.")?;
    if !needs_renewal(&workspace, now()) {
        return keychain::read(keychain::ACCESS).ok_or_else(|| {
            "The Slack token is not in the Keychain. Sign in to Slack again.".into()
        });
    }
    let refresh = keychain::read(keychain::REFRESH)
        .ok_or("The Slack sign-in ran out. Sign in to Slack again.")?;
    let tokens = match api::refresh(&refresh) {
        Ok(tokens) => tokens,
        Err(e) => {
            return renewed_elsewhere(&refresh).ok_or_else(|| {
                format!("The Slack sign-in could not be renewed ({e}). Sign in to Slack again.")
            })
        }
    };
    save(&tokens)?;
    with_db(db, |c| store::renewed(c, expires_at(tokens.expires_in)))?;
    Ok(tokens.access)
}

/// The access token another Harness saved after renewing with `used` first, as when the old app and the new one
/// overlap at a restart; `RENEWING` only keeps renewals apart within one process.
fn renewed_elsewhere(used: &str) -> Option<String> {
    keychain::read(keychain::REFRESH).filter(|now| now != used)?;
    keychain::read(keychain::ACCESS)
}

pub fn needs_renewal(workspace: &Workspace, now: i64) -> bool {
    workspace.expires_at > 0 && workspace.expires_at - now < MARGIN
}

/// Keeps both tokens in the Keychain; a refresh token Slack did not send keeps the one there.
pub fn save(tokens: &api::Tokens) -> Result<(), String> {
    keychain::save(keychain::ACCESS, &tokens.access)?;
    if !tokens.refresh.is_empty() {
        keychain::save(keychain::REFRESH, &tokens.refresh)?;
    }
    Ok(())
}

/// When a token that lasts `expires_in` seconds runs out; 0 for one that does not.
pub fn expires_at(expires_in: i64) -> i64 {
    if expires_in > 0 {
        now() + expires_in
    } else {
        0
    }
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
