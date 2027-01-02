//! What an email has beyond a chat message, kept with it in the inbox's tables, and what every email service (gmail.rs,
//! outlook.rs) does the same way: reading HTML (html.rs), parting off quoted text (quoted.rs), who a reply goes to
//! (recipients.rs), saving a thread (thread.rs), attached files (attachments.rs) and how far signing in is (account.rs).

pub(crate) mod account;
pub(crate) mod attachments;
pub(crate) mod html;
pub(crate) mod quoted;
pub(crate) mod recipients;
pub(crate) mod thread;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::store;
use crate::commands::settings::data_dir;
use crate::db;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Person {
    /// Empty when the email gave none.
    pub name: String,
    pub address: String,
    /// Whether it is the user, by any of the addresses they send from.
    pub me: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Attachment {
    /// Which part of the email it is.
    pub part: String,
    pub file_name: String,
    pub size: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Email {
    pub subject: String,
    /// Everyone it went to, those copied in too.
    pub recipients: Vec<Person>,
    /// The earlier emails quoted under its text.
    pub quoted: String,
    pub attachments: Vec<Attachment>,
    /// Who a reply goes to, and who else a reply to all is copied to. Never the user, unless they wrote to themselves.
    pub reply_to: Vec<Person>,
    pub reply_all_cc: Vec<Person>,
    /// Its own Message-ID header, and those of the emails before it, for a reply to name.
    pub message_id: String,
    pub references: String,
}

/// Deletes Harness's copy of the emails of the service `service`: its threads, the settings under `settings_keys`, and
/// the copies of attached files Claude was given. `c` is the open database.
pub fn delete_copies(app: &AppHandle, c: &Connection, service: &str, settings_keys: &[&str]) -> Result<(), String> {
    store::clear(c, service)?;
    settings_keys.iter().try_for_each(|key| db::delete_setting(c, key))?;
    let folder = data_dir(app)?.join(service);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(|e| format!("Could not delete Harness's copies of attachments: {e}"))?;
    }
    Ok(())
}
