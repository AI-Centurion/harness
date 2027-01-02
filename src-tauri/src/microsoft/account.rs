//! What Harness keeps about a Microsoft sign-in in its settings table; never a token.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::SignIn;
use crate::db;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Account {
    /// The name the organization gives the user.
    pub name: String,
    /// The address the user signs in with.
    pub address: String,
    /// The user's and the organization's ids at Microsoft, which marking a chat read needs.
    pub user_id: String,
    pub tenant_id: String,
    /// When the access token runs out, in seconds since 1970.
    pub expires_at: i64,
}

pub fn read(c: &Connection, sign_in: &SignIn) -> Result<Option<Account>, String> {
    Ok(db::get_setting(c, sign_in.account_key)?.and_then(|s| serde_json::from_str(&s).ok()))
}

pub fn save(c: &Connection, sign_in: &SignIn, account: &Account) -> Result<(), String> {
    db::set_setting(c, sign_in.account_key, &serde_json::to_string(account).map_err(|e| e.to_string())?)
}

pub fn clear(c: &Connection, sign_in: &SignIn) -> Result<(), String> {
    db::delete_setting(c, sign_in.account_key)
}
