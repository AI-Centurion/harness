//! Gmail: email threads as conversations of the inbox. Signing in (google.rs) is done in the browser; then a thread asks
//! Gmail every `EVERY` what changed (gmail/sync.rs). Google can end a sign-in, such as when the user removes Harness
//! from the account, so the emails here stay until the user signs out, or signs in to another account.

mod account;
mod attachments;
mod emails;
mod html;
mod message;
mod people;
mod quoted;
mod reply;
mod sync;
#[cfg(test)]
mod tests;

use std::time::Duration;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::helper::Status;
use super::store;
use super::{claude, MessagingEnabled};
use crate::commands::settings::data_dir;
use crate::google::api::{CallError, Google};
use crate::google::{self, cancel_sign_in, sign_in};
use crate::{db, with_db, Db};
use account::{account, begin, save, show, with_state};
pub use account::status;
pub use emails::{download, mark_read, save_attachment, send_reply};
use sync::New;
pub use sync::TabEmails;

/// As in the inbox's tables, and the folder Claude's copies of attachments are in.
pub const ID: &str = "gmail";
pub const NAME: &str = "Gmail";

const MAILBOX: &str = "https://gmail.googleapis.com/gmail/v1/users/me";
const MESSAGES: &str = "https://gmail.googleapis.com/gmail/v1/users/me/messages";
const EVERY: Duration = Duration::from_secs(20);

const PROGRESS_KEY: &str = "gmail_progress";
const TAB_EMAILS_KEY: &str = "gmail_tab_emails";

/// How far the inbox's copy of a mailbox is.
#[derive(Serialize, Deserialize, Default, Clone)]
struct Progress {
    /// Whose mailbox it is.
    address: String,
    /// Every address the user sends from.
    own_addresses: Vec<String>,
    /// Gmail's mark of the last change seen; none before the first look is done.
    history_id: Option<String>,
}

/// At Harness's start: reads the mailbox of the signed-in account, if there is one.
pub fn start(app: &AppHandle) {
    if !matches!(google::GMAIL.email(&app.state::<Db>()), Ok(Some(_))) {
        return;
    }
    if let Some(run) = begin("connecting") {
        let app = app.clone();
        std::thread::spawn(move || follow(&app, run));
    }
}

/// Opens Google's page in the browser, and reads the mailbox once the user has allowed it; `status` has how far it is.
pub fn link(app: &AppHandle) -> Result<(), String> {
    if !app.state::<MessagingEnabled>().0 {
        return Err("Gmail is not available yet.".into());
    }
    let Some(run) = begin("linking") else { return Ok(()) };
    let app = app.clone();
    std::thread::spawn(move || {
        let db = app.state::<Db>();
        match sign_in::sign_in(&google::GMAIL, &app, &db) {
            Ok(_) if show(run, with_state("connecting", None)) => follow(&app, run),
            // Cancelled just as Google answered.
            Ok(_) => drop(sign_in::sign_out(&google::GMAIL, &db)),
            Err(why) => {
                show(run, with_state("unlinked", Some(why)));
            }
        }
    });
    Ok(())
}

/// Cancels a sign-in that waits; else signs out and deletes Harness's copy of the emails.
pub fn unlink(app: &AppHandle) -> Result<(), String> {
    {
        let mut account = account();
        if account.status.state == "linking" {
            account.run += 1;
            account.status = with_state("unlinked", None);
            cancel_sign_in();
            return Ok(());
        }
    }
    let db = app.state::<Db>();
    claude::end_all(app, ID)?;
    sign_in::sign_out(&google::GMAIL, &db)?;
    let folder = data_dir(app)?.join(ID);
    let mut account = account();
    account.run += 1;
    account.status = with_state("unlinked", None);
    with_db(&db, |c| {
        store::clear(c, ID)?;
        db::delete_setting(c, TAB_EMAILS_KEY)?;
        db::delete_setting(c, PROGRESS_KEY)
    })?;
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(|e| format!("Could not delete Harness's copies of attachments: {e}"))?;
    }
    Ok(())
}

/// Looks for changes every `EVERY` until `run` ends, or the sign-in does.
fn follow(app: &AppHandle, run: u64) {
    loop {
        let status = match look(app, run) {
            Ok(address) => Status { account: Some(address), ..with_state("connected", None) },
            Err(CallError::SignInEnded(why)) => {
                show(run, with_state("unlinked", Some(why)));
                return;
            }
            Err(e) => Status { account: google::GMAIL.email(&app.state::<Db>()).ok().flatten(), ..with_state("disconnected", Some(e.into())) },
        };
        if !show(run, status) {
            return;
        }
        std::thread::sleep(EVERY);
    }
}

/// Saves what changed in the mailbox since the last look; the mailbox's address.
fn look(app: &AppHandle, run: u64) -> Result<String, CallError> {
    let db = app.state::<Db>();
    let google = google::GMAIL.google(&db)?;
    let mut progress = progress(app, run, &google)?;
    let changes = sync::changes(&google, progress.history_id.as_deref())?;
    for (id, new) in &changes.threads {
        // An older thread that was only read elsewhere is not brought in.
        let wanted = progress.history_id.is_none() || *new != New::None || with_db(&db, |c| store::has_conversation(c, ID, id))?;
        if wanted {
            save_thread(app, run, &google, &progress.own_addresses, id, new)?;
        }
    }
    progress.history_id = Some(changes.history_id);
    save(app, run, |c| save_progress(c, &progress))?;
    Ok(progress.address)
}

/// How far the inbox is with the signed-in account's mailbox. For another account than the last, it starts over, and
/// the last one's emails go.
fn progress(app: &AppHandle, run: u64, google: &Google) -> Result<Progress, CallError> {
    let db = app.state::<Db>();
    let address = google::GMAIL.email(&db)?.unwrap_or_default();
    let last = with_db(&db, last_progress)?;
    if let Some(last) = last.clone().filter(|p| p.address == address) {
        return Ok(last);
    }
    if last.is_some() {
        claude::end_all(app, ID)?;
    }
    let progress = Progress { own_addresses: own_addresses(google, &address)?, address, history_id: None };
    save(app, run, |c| store::clear(c, ID).and_then(|_| save_progress(c, &progress)))?;
    Ok(progress)
}

fn last_progress(c: &Connection) -> Result<Option<Progress>, String> {
    Ok(db::get_setting(c, PROGRESS_KEY)?.and_then(|p| serde_json::from_str(&p).ok()))
}

fn save_progress(c: &Connection, progress: &Progress) -> Result<(), String> {
    db::set_setting(c, PROGRESS_KEY, &serde_json::to_string(progress).map_err(|e| e.to_string())?)
}

/// The account's address and the others it may send from.
fn own_addresses(google: &Google, address: &str) -> Result<Vec<String>, CallError> {
    let others = google.get(&format!("{MAILBOX}/settings/sendAs"), &[])?;
    let others = others["sendAs"].as_array().into_iter().flatten().filter_map(|a| a["sendAsEmail"].as_str()).filter(|a| *a != address);
    Ok(std::iter::once(address).chain(others).map(String::from).collect())
}

/// Reads the thread `id` again and saves what the inbox does not have.
fn save_thread(app: &AppHandle, run: u64, google: &Google, own: &[String], id: &str, new: &New) -> Result<(), CallError> {
    let emails = sync::thread(google, id, own)?;
    let tab_emails = tab_emails(&app.state::<Db>())?;
    let updates = sync::updates(id, emails, new, tab_emails);
    Ok(save(app, run, |c| updates.iter().try_for_each(|u| store::save(c, ID, u)))?)
}

/// Which new emails open a tab.
pub fn tab_emails(db: &Db) -> Result<TabEmails, String> {
    Ok(with_db(db, |c| db::get_setting(c, TAB_EMAILS_KEY))?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

pub fn set_tab_emails(db: &Db, emails: TabEmails) -> Result<(), String> {
    with_db(db, |c| db::set_setting(c, TAB_EMAILS_KEY, &serde_json::to_string(&emails).map_err(|e| e.to_string())?))
}
