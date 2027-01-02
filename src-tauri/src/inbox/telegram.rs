//! Telegram, signed in as the user's own account by QR code, through the helper in `telegram/` (Rust, on the grammers
//! library). Telegram lets a program in only with an API ID and API hash from my.telegram.org, which the user adds on the
//! Telegram settings page: the ID is a setting, the hash is kept in the Keychain, so neither is in a backup.

use serde::Serialize;
use serde_json::json;

use super::helper::{Helper, Service};
use super::helper_build::HelperSource;
use crate::oauth::keychain::Keychain;
use crate::{db, with_db, Db};

/// Its helper shows a QR login link as soon as it starts with no account signed in.
pub const TELEGRAM: Service = Service {
    id: "telegram",
    name: "Telegram",
    source: HelperSource::CargoPackage("harness-telegram"),
    arguments: &[],
    link_argument: None,
    environment: Some(helper_environment),
};

const API_ID_SETTING: &str = "telegram_api_id";
const KEYCHAIN: Keychain =
    Keychain { item: if cfg!(debug_assertions) { "Harness Telegram (dev)" } else { "Harness Telegram" }, service: "Telegram API hash" };
/// The Keychain account the API hash is saved under.
const API_HASH_ACCOUNT: &str = "api_hash";
pub const NO_API_CREDENTIALS: &str = "Add the API ID and API hash from my.telegram.org first.";

/// What the settings page shows of the API credentials. The hash itself never leaves the Keychain but to the helper.
#[derive(Serialize, PartialEq, Debug)]
pub struct ApiCredentials {
    pub api_id: Option<String>,
    pub api_hash_saved: bool,
}

pub fn api_credentials(db: &Db) -> ApiCredentials {
    ApiCredentials { api_id: saved_api_id(db), api_hash_saved: KEYCHAIN.read(API_HASH_ACCOUNT).is_some() }
}

fn saved_api_id(db: &Db) -> Option<String> {
    with_db(db, |c| db::get_setting(c, API_ID_SETTING)).ok().flatten().filter(|id| !id.is_empty())
}

/// Saves the API ID and API hash, after checking they look like the ones my.telegram.org gives. An empty hash keeps the
/// saved one, so the ID can be changed alone.
pub fn save_api_credentials(db: &Db, api_id: &str, api_hash: &str) -> Result<(), String> {
    let (api_id, api_hash) = (api_id.trim(), api_hash.trim());
    check_api_credentials(api_id, api_hash)?;
    if !api_hash.is_empty() {
        KEYCHAIN.save(API_HASH_ACCOUNT, api_hash)?;
    }
    with_db(db, |c| db::set_setting(c, API_ID_SETTING, api_id))
}

fn check_api_credentials(api_id: &str, api_hash: &str) -> Result<(), String> {
    if api_id.is_empty() || api_id.len() > 10 || !api_id.chars().all(|c| c.is_ascii_digit()) {
        return Err("The API ID is a number, as my.telegram.org shows it.".into());
    }
    if !api_hash.is_empty() && (api_hash.len() != 32 || !api_hash.chars().all(|c| c.is_ascii_hexdigit())) {
        return Err("The API hash is 32 letters and digits, as my.telegram.org shows it.".into());
    }
    Ok(())
}

fn helper_environment(db: &Db) -> Result<Vec<(&'static str, String)>, String> {
    environment_of(saved_api_id(db), KEYCHAIN.read(API_HASH_ACCOUNT))
}

/// The helper reads the credentials from its environment, so they are on no command line.
fn environment_of(api_id: Option<String>, api_hash: Option<String>) -> Result<Vec<(&'static str, String)>, String> {
    match (api_id, api_hash) {
        (Some(id), Some(hash)) => Ok(vec![("TELEGRAM_API_ID", id), ("TELEGRAM_API_HASH", hash)]),
        _ => Err(NO_API_CREDENTIALS.into()),
    }
}

/// Gives the helper the account's two-step password while it asks for one. A wrong one is an error, and the helper keeps
/// asking. The password is neither logged nor saved.
pub fn submit_password(helper: &Helper, password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Type the password first.".into());
    }
    helper.ask(json!({ "type": "password", "text": password })).map(|_| ())
}

#[cfg(test)]
#[path = "telegram_tests.rs"]
mod tests;
