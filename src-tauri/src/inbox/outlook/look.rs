//! One look at an Outlook mailbox: which account it is, what changed since the last look, and saving the threads that
//! changed.

use std::collections::BTreeMap;

use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::progress::{last_progress, own_addresses, save_progress, Progress};
use super::{sync, tab_emails, ACCOUNT, ID};
use crate::inbox::email::thread::{self, New};
use crate::inbox::{claude, store};
use crate::microsoft::api::{CallError, Graph};
use crate::microsoft::OUTLOOK;
use crate::{with_db, Db};

/// How far back the first look at a folder reads, in days.
const FIRST_DAYS: i64 = 30;

/// Saves what changed in the mailbox since the last look; the mailbox's address.
pub(super) fn look(app: &AppHandle, run: u64) -> Result<String, CallError> {
    let db = app.state::<Db>();
    let graph = OUTLOOK.graph(&db)?;
    let mut progress = progress(app, run, &graph)?;
    let known = |id: &str| with_db(&db, |c| store::has_message(c, ID, id));
    let changes = sync::changes(&graph, &progress.delta_links, &harness_core::timers::github_time_days_ago(FIRST_DAYS), &known)?;
    for changed in &changes.threads {
        // An older thread that was only read elsewhere is not brought in.
        let wanted = changed.read_anyway || changed.new != New::None || with_db(&db, |c| store::has_conversation(c, ID, &changed.id))?;
        if wanted {
            save_thread(app, run, &graph, &progress, &changed.id, &changed.new)?;
        }
    }
    progress.delta_links = changes.delta_links;
    ACCOUNT.save(app, run, |c| save_progress(c, &progress))?;
    Ok(progress.address)
}

/// How far the inbox is with the signed-in account's mailbox. For another account than the last, it starts over, and
/// the last one's emails go.
fn progress(app: &AppHandle, run: u64, graph: &Graph) -> Result<Progress, CallError> {
    let db = app.state::<Db>();
    let address = OUTLOOK.email(&db)?.unwrap_or_default();
    let last = with_db(&db, last_progress)?;
    if let Some(last) = last.clone().filter(|p| p.address == address) {
        return Ok(last);
    }
    if last.is_some() {
        claude::end_all(app, ID)?;
    }
    let progress = Progress { own_addresses: own_addresses(graph, &address)?, folders: sync::folders(graph)?, address, delta_links: BTreeMap::new() };
    ACCOUNT.save(app, run, |c| store::clear(c, ID).and_then(|_| save_progress(c, &progress)))?;
    Ok(progress)
}

/// Reads the thread `id` again and saves what the inbox does not have.
pub(super) fn save_thread(app: &AppHandle, run: u64, graph: &Graph, progress: &Progress, id: &str, new: &New) -> Result<(), CallError> {
    let tab_emails = tab_emails(&app.state::<Db>())?;
    let chosen = |m: &Value| tab_emails.includes(m, &progress.folders);
    let emails = sync::thread(graph, id, &progress.own_addresses, &progress.folders, &chosen)?;
    let updates = thread::updates(id, emails, new);
    Ok(ACCOUNT.save(app, run, |c| updates.iter().try_for_each(|u| store::save(c, ID, u)))?)
}

