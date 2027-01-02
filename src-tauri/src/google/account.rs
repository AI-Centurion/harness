//! What Harness keeps about the Google sign-in in its settings table; never a token.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db;

const ACCOUNT_KEY: &str = "google_account";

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

pub fn read(c: &Connection) -> Result<Option<Account>, String> {
    Ok(db::get_setting(c, ACCOUNT_KEY)?.and_then(|s| serde_json::from_str(&s).ok()))
}

pub fn status(c: &Connection) -> Result<Status, String> {
    Ok(Status { email: read(c)?.map(|a| a.email) })
}

pub fn save(c: &Connection, account: &Account) -> Result<(), String> {
    db::set_setting(c, ACCOUNT_KEY, &serde_json::to_string(account).map_err(|e| e.to_string())?)
}

pub fn clear(c: &Connection) -> Result<(), String> {
    db::delete_setting(c, ACCOUNT_KEY)
}
