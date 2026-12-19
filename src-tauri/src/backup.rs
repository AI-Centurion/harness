//! The nightly backup of the app's database to `repo::REPO`, a private repository on the user's GitHub account: once
//! a day, in the hour from 3 am, while backups are on in Settings, and right away when they are turned on. Each backup
//! writes the month's folder with two copies of the database: `PLAIN`, with every secret blanked
//! (`snapshot::SECRETS`), and `ENCRYPTED`, the whole database encrypted with the backup key (encrypt.rs), which the
//! Keychain keeps so the backup runs unattended. There is no restore.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use crate::commands::settings::data_dir;
use crate::{accounts, db, overnight, usage, with_db, Db};

mod encrypt;
mod repo;
mod snapshot;

/// The setting keys of the switch ("true", "false", or none while the user was never asked), of the local date
/// (YYYY-MM-DD) of the last nightly run, of the time of the last backup that worked (Unix seconds), and of the error
/// of the last backup that failed (empty after one that worked).
pub const ENABLED: &str = "backup_enabled";
const LAST_DAY: &str = "backup_last_day";
const LAST_AT: &str = "backup_last_at";
const ERROR: &str = "backup_error";
/// The names of the two copies in a month's folder.
const PLAIN: &str = "harness.plain.db";
const ENCRYPTED: &str = "harness.db.enc";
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
    std::thread::spawn(move || back_up(&app));
    Ok(made)
}

/// Turns backups off; the repository and the Keychain's key stay.
pub fn disable(c: &Connection) -> Result<(), String> {
    db::set_setting(c, ENABLED, "false")
}

/// The backup key, for Settings to show.
pub fn key() -> Result<String, String> {
    accounts::backup_key()?.ok_or_else(|| "There is no backup key yet: turn backups on to make one.".into())
}

/// Looks every minute for the night's backup, then runs it.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = tick(&app) {
            eprintln!("backup: {e}");
        }
        std::thread::sleep(Duration::from_secs(60));
    });
}

fn tick(app: &AppHandle) -> Result<(), String> {
    let Some((today, hour)) = overnight::local_now() else { return Ok(()) };
    if with_db(&app.state::<Db>(), |c| claim_night(c, &today, hour))? {
        back_up(app);
    }
    Ok(())
}

/// Whether tonight's backup is due: backups are on, and `overnight::claim_day` claims today.
fn claim_night(c: &Connection, today: &str, hour: i32) -> Result<bool, String> {
    Ok(choice(c)? == Some(true) && overnight::claim_day(c, LAST_DAY, today, hour)?)
}

/// Runs a backup unless one is running, and records how it went for Settings.
fn back_up(app: &AppHandle) {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let month = overnight::local_now().map(|(today, _)| today[..7].to_string());
    let result = match (data_dir(app), month) {
        (Ok(dir), Some(month)) => run(&dir, &month),
        (Err(e), _) => Err(e),
        (_, None) => Err("Could not read the clock.".into()),
    };
    RUNNING.store(false, Ordering::SeqCst);
    if let Err(e) = with_db(&app.state::<Db>(), |c| record(c, &result)) {
        eprintln!("backup: {e}");
    }
}

/// Saves the outcome of a backup: its time when it worked, else its error.
fn record(c: &Connection, result: &Result<(), String>) -> Result<(), String> {
    match result {
        Ok(()) => {
            db::set_setting(c, LAST_AT, &usage::now().to_string())?;
            db::set_setting(c, ERROR, "")
        }
        Err(e) => db::set_setting(c, ERROR, e),
    }
}

/// Backs up the database in the data folder `dir` into `month`'s folder of the repository.
fn run(dir: &Path, month: &str) -> Result<(), String> {
    let key = accounts::backup_key()?.ok_or("The backup key is not in the Keychain. Turn backups off and on again in Settings.")?;
    let work = dir.join(WORK);
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = write_copies(&dir.join("harness.db"), &work, &key).and_then(|(plain, encrypted)| {
        let clone = dir.join(CLONE);
        repo::ensure(&clone)?;
        repo::publish(&clone, month, &[(&plain, PLAIN), (&encrypted, ENCRYPTED)])
    });
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// Copies the database at `live` into `work` and makes the two copies from it: the plain one and the encrypted one.
fn write_copies(live: &Path, work: &Path, key: &str) -> Result<(PathBuf, PathBuf), String> {
    let plain = work.join(PLAIN);
    let encrypted = work.join(ENCRYPTED);
    snapshot::take(live, &plain)?;
    encrypt::encrypt_file(&plain, &encrypted, key)?;
    snapshot::blank_secrets(&plain)?;
    Ok((plain, encrypted))
}

#[cfg(test)]
mod tests;
