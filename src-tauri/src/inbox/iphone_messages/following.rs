//! While iPhone Messages is connected: a thread that reads what changed in Messages every `EVERY`, and shows whether it
//! can.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use super::super::account::with_state;
use super::super::helper::Status;
use super::super::store;
use super::contacts::ContactNames;
use super::database::{MessagesDatabase, OpenError};
use super::sync::{self, EditsSeen, Progress};
use super::{access, account, MissingAccess, Places, ID, PROGRESS_KEY};
use crate::{db, with_db, Db};

const EVERY: Duration = Duration::from_secs(3);
/// How often the contacts' names are read again.
const NAMES_EVERY: Duration = Duration::from_secs(5 * 60);
/// What the settings page calls the connected account.
const ACCOUNT_NAME: &str = "Messages on this Mac";

/// What a run of reading keeps from one look to the next.
#[derive(Default)]
struct Reading {
    edits_seen: EditsSeen,
    names: ContactNames,
    /// When the contacts' names were read; never yet when none.
    names_read_at: Option<Instant>,
}

impl Reading {
    /// Reads the contacts' names again every `NAMES_EVERY`.
    fn refresh_names(&mut self, address_book: &Path) {
        if self.names_read_at.is_none_or(|at| at.elapsed() > NAMES_EVERY) {
            self.names = ContactNames::read(address_book);
            self.names_read_at = Some(Instant::now());
        }
    }
}

/// Reads what is new every `EVERY` until `run` ends.
pub fn follow(app: &AppHandle, run: u64, places: &Places) {
    let mut reading = Reading::default();
    loop {
        let status = match look(app, run, places, &mut reading) {
            Ok(()) => Status { account: Some(ACCOUNT_NAME.into()), ..with_state("connected", None) },
            Err(e) => {
                if e == OpenError::NoPermission {
                    access::set_missing(Some(MissingAccess::FullDiskAccess));
                }
                Status { account: Some(ACCOUNT_NAME.into()), ..with_state("disconnected", Some(e.to_text())) }
            }
        };
        if !account().show(run, status) {
            return;
        }
        std::thread::sleep(EVERY);
    }
}

/// Saves what changed in Messages since the last look, unless `run` has ended.
fn look(app: &AppHandle, run: u64, places: &Places, reading: &mut Reading) -> Result<(), OpenError> {
    let database = MessagesDatabase::open(&places.chat_database)?;
    access::given(MissingAccess::FullDiskAccess);
    let db = app.state::<Db>();
    let progress = with_db(&db, last_progress).map_err(OpenError::Other)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    reading.refresh_names(&places.address_book);
    let (updates, progress) = sync::look(&database, &reading.names, progress, &mut reading.edits_seen, now)?;
    // Disconnecting waits for this, so nothing comes back after it.
    let account = account();
    if account.run != run {
        return Ok(());
    }
    with_db(&db, |c| {
        updates.iter().try_for_each(|u| store::save(c, ID, u))?;
        db::set_setting(c, PROGRESS_KEY, &serde_json::to_string(&progress).map_err(|e| e.to_string())?)
    })
    .map_err(OpenError::Other)
}

fn last_progress(c: &Connection) -> Result<Option<Progress>, String> {
    Ok(db::get_setting(c, PROGRESS_KEY)?.and_then(|p| serde_json::from_str(&p).ok()))
}

