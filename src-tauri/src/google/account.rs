//! What Harness keeps about the Google sign-in in its settings table; never a token.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::SignIn;
use crate::db;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Account {
    pub email: String,
    /// When the access token runs out, in seconds since 1970.
    pub expires_at: i64,
}

/// What Settings shows: the signed-in account's email address, or none.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Status {
    pub email: Option<String>,
}

pub fn read(c: &Connection, sign_in: &SignIn) -> Result<Option<Account>, String> {
    Ok(db::get_setting(c, sign_in.account_key)?.and_then(|s| serde_json::from_str(&s).ok()))
}

pub fn status(c: &Connection, sign_in: &SignIn) -> Result<Status, String> {
    Ok(Status { email: read(c, sign_in)?.map(|a| a.email) })
}

pub fn save(c: &Connection, sign_in: &SignIn, account: &Account) -> Result<(), String> {
    db::set_setting(c, sign_in.account_key, &serde_json::to_string(account).map_err(|e| e.to_string())?)
}

pub fn clear(c: &Connection, sign_in: &SignIn) -> Result<(), String> {
    db::delete_setting(c, sign_in.account_key)
}
