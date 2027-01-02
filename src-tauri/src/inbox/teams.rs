//! Microsoft Teams: the user's one-to-one and group chats as conversations of the inbox, read through Microsoft Graph.
//! Signing in (microsoft.rs) is done in the browser; then a thread asks Graph every `EVERY` what changed
//! (teams/sync.rs), waiting longer when Graph asks it to. The chats here stay until the user disconnects, or signs in
//! to another account. Teams has no setting for muted chats in Graph, so Harness's own Mute is used.

mod account;
mod body;
mod chat;
mod download;
mod mark_read;
mod messages;
mod progress;
mod send;
mod sync;
mod updates;
#[cfg(test)]
mod tests;

use std::time::Duration;

use tauri::{AppHandle, Manager};

use super::helper::Status;
use super::store;
use super::{claude, MessagingEnabled};
use crate::commands::settings::data_dir;
use crate::microsoft::graph::CallError;
use crate::microsoft::{self, sign_in};
use crate::{with_db, Db};
use account::{account, begin, show};
pub use account::status;
use super::gmail::account::with_state;
pub use download::download;
pub use mark_read::mark_read;
pub use send::send;

/// As in the inbox's tables, and the folder Harness's copies of pictures and files are in.
pub const ID: &str = "teams";
pub const NAME: &str = "Microsoft Teams";

const EVERY: Duration = Duration::from_secs(20);
/// The longest Harness waits when Graph asks it to.
const LONGEST_PAUSE: Duration = Duration::from_secs(10 * 60);

/// At Harness's start: reads the chats of the signed-in account, if there is one.
pub fn start(app: &AppHandle) {
    if !matches!(microsoft::TEAMS.account(&app.state::<Db>()), Ok(Some(_))) {
        return;
    }
    if let Some(run) = begin("connecting") {
        let app = app.clone();
        std::thread::spawn(move || follow(&app, run));
    }
}

/// Opens Microsoft's page in the browser, and reads the chats once the user has signed in; `status` has how far it is.
pub fn link(app: &AppHandle) -> Result<(), String> {
    if !app.state::<MessagingEnabled>().0 {
        return Err("Microsoft Teams is not available yet.".into());
    }
    let Some(run) = begin("linking") else { return Ok(()) };
    let app = app.clone();
    std::thread::spawn(move || {
        let db = app.state::<Db>();
        match sign_in::sign_in(&microsoft::TEAMS, &app, &db) {
            Ok(_) if show(run, with_state("connecting", None)) => follow(&app, run),
            // Cancelled just as Microsoft answered.
            Ok(_) => drop(sign_in::sign_out(&microsoft::TEAMS, &db)),
            Err(why) => {
                show(run, with_state("unlinked", Some(why)));
            }
        }
    });
    Ok(())
}

/// Cancels a sign-in that waits; else stops reading, ends Claude's conversations, signs out and deletes Harness's copy
/// of the chats.
pub fn unlink(app: &AppHandle) -> Result<(), String> {
    {
        let mut account = account();
        if account.status.state == "linking" {
            account.replace_run("unlinked");
            sign_in::cancel_sign_in();
            return Ok(());
        }
    }
    let db = app.state::<Db>();
    claude::end_all(app, ID)?;
    sign_in::sign_out(&microsoft::TEAMS, &db)?;
    let folder = data_dir(app)?.join(ID);
    let mut account = account();
    account.replace_run("unlinked");
    with_db(&db, |c| store::clear(c, ID).and_then(|_| progress::clear(c)))?;
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(|e| format!("Could not delete Harness's copies of Teams files: {e}"))?;
    }
    Ok(())
}

/// Looks for changes every `EVERY`, or after the pause Graph asks for, until `run` ends or the sign-in does.
fn follow(app: &AppHandle, run: u64) {
    loop {
        let mut pause = EVERY;
        let status = match sync::look(app, run) {
            Ok(address) => Status { account: Some(address), ..with_state("connected", None) },
            Err(CallError::SignInEnded(why)) => {
                show(run, with_state("unlinked", Some(why)));
                return;
            }
            Err(CallError::Throttled(asked)) => {
                pause = asked.clamp(EVERY, LONGEST_PAUSE);
                Status { account: signed_in_address(app), ..with_state("connected", None) }
            }
            Err(e) => Status { account: signed_in_address(app), ..with_state("disconnected", Some(e.into())) },
        };
        if !show(run, status) {
            return;
        }
        std::thread::sleep(pause);
    }
}

fn signed_in_address(app: &AppHandle) -> Option<String> {
    microsoft::TEAMS.account(&app.state::<Db>()).ok().flatten().map(|a| a.address)
}
