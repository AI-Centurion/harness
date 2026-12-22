//! The nightly backup of the app's database to `repo::REPO`, a private repository on the user's GitHub account: once
//! a day, in the hour from 3 am, while backups are on in Settings, and right away when they are turned on. Each backup
//! writes the month's folder with two copies of the database, both without the tables that only cache what GitHub
//! holds (`snapshot::CACHES`) and both xz-compressed (compress.rs): `PLAIN`, with every secret blanked
//! (`snapshot::SECRETS`), and `ENCRYPTED`, the whole database encrypted with the backup key (encrypt.rs), which the
//! Keychain keeps so the backup runs unattended. There is no restore. After each backup the clone is added to the System project's contexts, so
//! System's agents can read the plain copy.

use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use crate::{accounts, db, with_db, Db};

mod compress;
mod encrypt;
mod job;
mod repo;
mod snapshot;

pub use job::start;

/// The setting keys of the switch ("true", "false", or none while the user was never asked), of the local date
/// (YYYY-MM-DD) of the last nightly run, of the time of the last backup that worked (Unix seconds), and of the error
/// of the last backup that failed (empty after one that worked).
const ENABLED: &str = "backup_enabled";
const LAST_DAY: &str = "backup_last_day";
const LAST_AT: &str = "backup_last_at";
const ERROR: &str = "backup_error";
/// The names of the two copies in a month's folder.
const PLAIN: &str = "harness.plain.db.xz";
const ENCRYPTED: &str = "harness.db.xz.enc";
/// The folders in the app's data folder of the clone and of the files a backup is made from.
const CLONE: &str = "backup-repo";
const WORK: &str = "backup-work";

/// Set while a backup runs, so the night's and a just-turned-on one never run at once.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Whether backups are on (Some(true)), off (Some(false)), or never chosen (None), which setup asks about.
pub fn choice(c: &Connection) -> Result<Option<bool>, String> {
    Ok(db::get_setting(c, ENABLED)?.map(|v| v == "true"))
}

/// What Settings shows: the switch, the last backup that worked, and the error of the last that failed.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Status {
    enabled: Option<bool>,
    last_at: Option<u64>,
    error: Option<String>,
    running: bool,
}

pub fn status(c: &Connection) -> Result<Status, String> {
    Ok(Status {
        enabled: choice(c)?,
        last_at: db::get_setting(c, LAST_AT)?.and_then(|v| v.parse().ok()),
        error: db::get_setting(c, ERROR)?.filter(|e| !e.is_empty()),
        running: RUNNING.load(Ordering::Relaxed),
    })
}

/// Turns backups on and starts the first one. Makes the backup key the first time; returns it then, for the user to
/// save, and None when the Keychain had one already.
pub fn enable(app: &AppHandle) -> Result<Option<String>, String> {
    let made = match accounts::backup_key()? {
        Some(_) => None,
        None => {
            let key = encrypt::new_key()?;
            accounts::save_backup_key(&key)?;
            Some(key)
        }
    };
    with_db(&app.state::<Db>(), |c| db::set_setting(c, ENABLED, "true"))?;
    let app = app.clone();
    std::thread::spawn(move || job::back_up(&app));
    Ok(made)
}

/// Turns backups off; the repository and the Keychain's key stay.
pub fn disable(c: &Connection) -> Result<(), String> {
    db::set_setting(c, ENABLED, "false")
}

/// The backup key, for Settings to show.
pub fn key() -> Result<String, String> {
    accounts::backup_key()?
        .ok_or_else(|| "There is no backup key yet: turn backups on to make one.".into())
}

#[cfg(test)]
mod tests;
