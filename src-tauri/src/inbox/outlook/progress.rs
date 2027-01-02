//! How far the inbox's copy of the mailbox is, kept in the settings table.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::sync::Folders;
use super::PROGRESS_KEY;
use crate::db;
use crate::microsoft::api::{CallError, Graph};

/// How far the inbox's copy of a mailbox is.
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Progress {
    /// Whose mailbox it is.
    pub address: String,
    /// Every address the user sends from.
    pub own_addresses: Vec<String>,
    pub folders: Folders,
    /// Graph's delta link for each followed folder, by its well-known name; none before the first look at it.
    pub delta_links: BTreeMap<String, String>,
}

pub fn last_progress(c: &Connection) -> Result<Option<Progress>, String> {
    Ok(db::get_setting(c, PROGRESS_KEY)?.and_then(|p| serde_json::from_str(&p).ok()))
}

pub fn save_progress(c: &Connection, progress: &Progress) -> Result<(), String> {
    db::set_setting(c, PROGRESS_KEY, &serde_json::to_string(progress).map_err(|e| e.to_string())?)
}

/// The account's address and the others its mailbox has, which the user may send from.
pub fn own_addresses(graph: &Graph, address: &str) -> Result<Vec<String>, CallError> {
    let me = graph.get("/me", &[("$select", "mail,userPrincipalName")])?;
    let mut own = vec![address.to_string()];
    for other in [&me["mail"], &me["userPrincipalName"]].into_iter().filter_map(Value::as_str) {
        if other.contains('@') && !own.iter().any(|a| a.eq_ignore_ascii_case(other)) {
            own.push(other.into());
        }
    }
    Ok(own)
}

