//! How far the inbox's copy of the chats is, in the settings table.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db;

const PROGRESS_KEY: &str = "teams_progress";

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct Progress {
    /// Whose chats they are: the user's id at Microsoft.
    pub user_id: String,
    /// When the first look was, in seconds since 1970: older messages open no tab.
    pub since: i64,
    /// For each chat read, the newest change to its messages seen, as Graph writes times.
    pub chats: BTreeMap<String, String>,
}

pub fn load(c: &Connection) -> Result<Option<Progress>, String> {
    Ok(db::get_setting(c, PROGRESS_KEY)?.and_then(|p| serde_json::from_str(&p).ok()))
}

pub fn save(c: &Connection, progress: &Progress) -> Result<(), String> {
    db::set_setting(c, PROGRESS_KEY, &serde_json::to_string(progress).map_err(|e| e.to_string())?)
}

pub fn clear(c: &Connection) -> Result<(), String> {
    db::delete_setting(c, PROGRESS_KEY)
}
