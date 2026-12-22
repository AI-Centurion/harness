//! The backup job: the nightly loop that claims the night's backup, and one backup's run, from the snapshot to the
//! push, with its outcome saved for Settings.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use super::{
    choice, compress, encrypt, repo, snapshot, CLONE, ENCRYPTED, ERROR, LAST_AT, LAST_DAY, PLAIN,
    RUNNING, WORK,
};
use crate::commands::settings::data_dir;
use crate::{accounts, db, overnight, usage, with_db, Db};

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
    let Some((today, hour)) = overnight::local_now() else {
        return Ok(());
    };
    if with_db(&app.state::<Db>(), |c| claim_night(c, &today, hour))? {
        back_up(app);
    }
    Ok(())
}

/// Whether tonight's backup is due: backups are on, and `overnight::claim_day` claims today.
pub(super) fn claim_night(c: &Connection, today: &str, hour: i32) -> Result<bool, String> {
    Ok(choice(c)? == Some(true) && overnight::claim_day(c, LAST_DAY, today, hour)?)
}

/// Runs a backup unless one is running, and records how it went for Settings.
pub(super) fn back_up(app: &AppHandle) {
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
    let clone = data_dir(app).ok().map(|dir| dir.join(CLONE));
    let saved = with_db(&app.state::<Db>(), |c| {
        if let (Ok(()), Some(clone)) = (&result, &clone) {
            if let Err(e) = add_to_system(c, clone) {
                eprintln!("backup: {e}");
            }
        }
        record(c, &result)
    });
    if let Err(e) = saved {
        eprintln!("backup: {e}");
    }
}

/// Adds the backup clone to the System project's contexts, so its agents can read the backup; does nothing if it is already there.
pub(super) fn add_to_system(c: &Connection, clone: &Path) -> Result<(), String> {
    let system = db::system_project(c)?;
    db::add_project_context(c, &system.id, &clone.to_string_lossy())?;
    Ok(())
}

/// Saves the outcome of a backup: its time when it worked, else its error.
pub(super) fn record(c: &Connection, result: &Result<(), String>) -> Result<(), String> {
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
    let key = accounts::backup_key()?.ok_or(
        "The backup key is not in the Keychain. Turn backups off and on again in Settings.",
    )?;
    let work = dir.join(WORK);
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result =
        write_copies(&dir.join("harness.db"), &work, &key).and_then(|(plain, encrypted)| {
            let clone = dir.join(CLONE);
            repo::ensure(&clone)?;
            repo::publish(&clone, month, &[(&plain, PLAIN), (&encrypted, ENCRYPTED)])
        });
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// Copies the database at `live` into `work`, without its caches, and makes the two copies from it, each compressed:
/// the encrypted one, then the plain one once its secrets are blanked.
pub(super) fn write_copies(
    live: &Path,
    work: &Path,
    key: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let database = work.join("harness.db");
    let compressed = work.join("harness.db.xz");
    let plain = work.join(PLAIN);
    let encrypted = work.join(ENCRYPTED);
    snapshot::take(live, &database)?;
    snapshot::empty_caches(&database)?;
    compress::xz_file(&database, &compressed)?;
    encrypt::encrypt_file(&compressed, &encrypted, key)?;
    snapshot::blank_secrets(&database)?;
    compress::xz_file(&database, &plain)?;
    Ok((plain, encrypted))
}
