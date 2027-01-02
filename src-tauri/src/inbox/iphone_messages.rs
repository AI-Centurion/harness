//! iPhone Messages: the iMessages and texts of the Messages app on this Mac, which Harness reads from Messages' own
//! database (iphone_messages/database.rs), with no helper program, so macOS gives Full Disk Access to Harness alone.
//! While connected, a thread looks for new rows every few seconds (iphone_messages/following.rs). Replies go through the Messages
//! app (iphone_messages/send.rs). Messages' database is never written to, so marking a chat read stays in Harness.

mod access;
mod attachments;
mod contacts;
mod database;
mod following;
mod message_text;
mod open_error;
mod send;
mod sync;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::account::{with_state, Account};
use super::helper::Status;
use super::media_file::MediaFile;
use super::store::{self, Conversation, Message};
use super::{claude, MessagingEnabled};
use crate::commands::settings::data_dir;
use crate::{db, with_db, Db};
pub use access::{open_settings, MissingAccess};
use database::{MessagesDatabase, OpenError};

/// As in the inbox's tables, and the folder Harness keeps its copies of attachments in.
pub const ID: &str = "iphone_messages";
pub const NAME: &str = "iPhone Messages";

const LINKED_KEY: &str = "iphone_messages_linked";
const PROGRESS_KEY: &str = "iphone_messages_progress";
const OSASCRIPT: &str = "/usr/bin/osascript";

/// Where Messages and Contacts keep their data on this Mac, and Harness its own.
pub struct Places {
    pub chat_database: PathBuf,
    pub address_book: PathBuf,
    /// The user's home folder, which attachment paths starting with `~` are in.
    pub home: PathBuf,
    /// Harness's folder for the service: its copies of attachments and the script that sends replies.
    pub harness_folder: PathBuf,
}

impl Places {
    fn of(app: &AppHandle) -> Result<Places, String> {
        let home = app.path().home_dir().map_err(|e| e.to_string())?;
        Ok(Places {
            chat_database: home.join("Library/Messages/chat.db"),
            address_book: home.join("Library/Application Support/AddressBook"),
            harness_folder: data_dir(app)?.join(ID),
            home,
        })
    }
}

#[derive(Serialize)]
pub struct IPhoneMessagesStatus {
    #[serde(flatten)]
    pub status: Status,
    /// What macOS must allow before Harness can read or answer the chats.
    pub missing_access: Option<MissingAccess>,
}

static ACCOUNT: LazyLock<Mutex<Account>> = LazyLock::new(|| Mutex::new(Account::unlinked()));

fn account() -> MutexGuard<'static, Account> {
    ACCOUNT.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn status() -> IPhoneMessagesStatus {
    IPhoneMessagesStatus { status: account().status.clone(), missing_access: access::missing() }
}

fn is_linked(db: &Db) -> bool {
    with_db(db, |c| db::get_setting(c, LINKED_KEY)).ok().flatten().as_deref() == Some("true")
}

/// At Harness's start, with messaging on: reads the chats again if the user connected them.
pub fn start(app: &AppHandle) {
    if is_linked(&app.state::<Db>()) {
        begin_following(app);
    }
}

/// Connects once macOS lets Harness read the chats; `status` says what is missing if it does not.
pub fn link(app: &AppHandle) -> Result<(), String> {
    if !app.state::<MessagingEnabled>().0 {
        return Err("iPhone Messages is not available yet.".into());
    }
    match MessagesDatabase::open(&Places::of(app)?.chat_database) {
        Err(OpenError::NoPermission) => {
            access::set_missing(Some(MissingAccess::FullDiskAccess));
            return Ok(());
        }
        Err(e) => return Err(e.to_text()),
        Ok(_) => access::given(MissingAccess::FullDiskAccess),
    }
    with_db(&app.state::<Db>(), |c| db::set_setting(c, LINKED_KEY, "true"))?;
    begin_following(app);
    Ok(())
}

/// Stops reading the chats, and deletes Harness's copy of them. Messages keeps them.
pub fn unlink(app: &AppHandle) -> Result<(), String> {
    claude::end_all(app, ID)?;
    let folder = Places::of(app)?.harness_folder;
    let mut account = account();
    account.replace_run("unlinked");
    access::set_missing(None);
    with_db(&app.state::<Db>(), |c| {
        store::clear(c, ID)?;
        db::delete_setting(c, LINKED_KEY)?;
        db::delete_setting(c, PROGRESS_KEY)
    })?;
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(|e| format!("Could not delete Harness's copies of attachments: {e}"))?;
    }
    Ok(())
}

fn begin_following(app: &AppHandle) {
    let Some(run) = account().begin("connecting") else { return };
    let app = app.clone();
    std::thread::spawn(move || match Places::of(&app) {
        Ok(places) => following::follow(&app, run, &places),
        Err(e) => drop(account().show(run, with_state("disconnected", Some(e)))),
    });
}

/// Sends `text` to the chat through the Messages app. It comes back from Messages' database like any message, so it
/// shows once.
pub fn send(app: &AppHandle, to: &Conversation, text: &str) -> Result<(), String> {
    let places = Places::of(app)?;
    match send::send(Path::new(OSASCRIPT), &places.harness_folder, &to.address, text) {
        Ok(()) => {
            access::given(MissingAccess::Automation);
            Ok(())
        }
        Err(e) => {
            if e == send::SendError::NotAllowed {
                access::set_missing(Some(MissingAccess::Automation));
            }
            Err(e.to_text())
        }
    }
}

/// The message's photo or file, copied from where Messages keeps it.
pub fn download(app: &AppHandle, message: &Message) -> Result<MediaFile, String> {
    let places = Places::of(app)?;
    attachments::open(message, &places.home, &places.harness_folder.join("attachments"))
}
