//! Outlook: email threads of a Microsoft account as conversations of the inbox, as Gmail's are (gmail.rs). Signing in
//! (microsoft.rs) is done in the browser; then a thread asks Microsoft Graph every `EVERY` what changed in the inbox and
//! in sent items (outlook/sync.rs). The emails here stay until the user signs out, or signs in to another account.

mod emails;
mod look;
mod message;
mod progress;
mod sync;
mod tab_emails;
#[cfg(test)]
mod tests;

use std::time::Duration;

use tauri::{AppHandle, Manager};

use super::email::account::{with_state, MailboxAccount};
use super::email;
use super::helper::Status;
use super::{claude, MessagingEnabled};
use crate::microsoft::api::CallError;
use crate::microsoft::{cancel_sign_in, sign_in, OUTLOOK};
use crate::{with_db, Db};
pub use emails::{download, mark_read, save_attachment, send_reply};
use look::look;
pub use tab_emails::{set_tab_emails, tab_emails, TabEmails};

/// As in the inbox's tables, and the folder Claude's copies of attachments are in.
pub const ID: &str = "outlook";
pub const NAME: &str = "Outlook";

const EVERY: Duration = Duration::from_secs(20);

const PROGRESS_KEY: &str = "outlook_progress";
const TAB_EMAILS_KEY: &str = "outlook_tab_emails";

/// How far signing in to Outlook is, and which sign-in the work in progress belongs to.
static ACCOUNT: MailboxAccount = MailboxAccount::new();

pub fn status() -> Status {
    ACCOUNT.status()
}

/// At Harness's start: reads the mailbox of the signed-in account, if there is one.
pub fn start(app: &AppHandle) {
    if !matches!(OUTLOOK.email(&app.state::<Db>()), Ok(Some(_))) {
        return;
    }
    if let Some(run) = ACCOUNT.begin("connecting") {
        let app = app.clone();
        std::thread::spawn(move || follow(&app, run));
    }
}

/// Opens Microsoft's page in the browser, and reads the mailbox once the user has allowed it; `status` has how far it is.
pub fn link(app: &AppHandle) -> Result<(), String> {
    if !app.state::<MessagingEnabled>().0 {
        return Err("Outlook is not available yet.".into());
    }
    let Some(run) = ACCOUNT.begin("linking") else { return Ok(()) };
    let app = app.clone();
    std::thread::spawn(move || {
        let db = app.state::<Db>();
        match sign_in::sign_in(&OUTLOOK, &app, &db) {
            Ok(_) if ACCOUNT.show(run, with_state("connecting", None)) => follow(&app, run),
            // Cancelled just as Microsoft answered.
            Ok(_) => drop(sign_in::sign_out(&OUTLOOK, &db)),
            Err(why) => {
                ACCOUNT.show(run, with_state("unlinked", Some(why)));
            }
        }
    });
    Ok(())
}

/// Cancels a sign-in that waits; else signs out and deletes Harness's copy of the emails.
pub fn unlink(app: &AppHandle) -> Result<(), String> {
    {
        let mut account = ACCOUNT.lock();
        if account.status.state == "linking" {
            account.replace_run("unlinked");
            cancel_sign_in();
            return Ok(());
        }
    }
    let db = app.state::<Db>();
    claude::end_all(app, ID)?;
    sign_in::sign_out(&OUTLOOK, &db)?;
    let mut account = ACCOUNT.lock();
    account.replace_run("unlinked");
    with_db(&db, |c| email::delete_copies(app, c, ID, &[TAB_EMAILS_KEY, PROGRESS_KEY]))
}

/// Looks for changes every `EVERY` until `run` ends, or the sign-in does.
fn follow(app: &AppHandle, run: u64) {
    loop {
        let status = match look(app, run) {
            Ok(address) => Status { account: Some(address), ..with_state("connected", None) },
            Err(CallError::SignInEnded(why)) => {
                ACCOUNT.show(run, with_state("unlinked", Some(why)));
                return;
            }
            Err(e) => Status { account: OUTLOOK.email(&app.state::<Db>()).ok().flatten(), ..with_state("disconnected", Some(e.into())) },
        };
        if !ACCOUNT.show(run, status) {
            return;
        }
        std::thread::sleep(EVERY);
    }
}
