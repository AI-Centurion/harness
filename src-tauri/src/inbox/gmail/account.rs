//! How far signing in to Gmail is, and which sign-in the work in progress belongs to.

use std::sync::{LazyLock, Mutex, MutexGuard};

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use super::super::account::Account;
pub use super::super::account::with_state;
use super::super::helper::Status;
use crate::{with_db, Db};

static ACCOUNT: LazyLock<Mutex<Account>> = LazyLock::new(|| Mutex::new(Account::unlinked()));

pub fn account() -> MutexGuard<'static, Account> {
    ACCOUNT.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn status() -> Status {
    account().status.clone()
}

/// `Account::show` on the signed-in account.
pub fn show(run: u64, status: Status) -> bool {
    account().show(run, status)
}

/// `Account::begin` on the signed-in account.
pub fn begin(state: &str) -> Option<u64> {
    account().begin(state)
}

/// Makes `change`, unless `run` has ended. Signing out waits for it, so nothing comes back after that.
pub fn save(app: &AppHandle, run: u64, change: impl FnOnce(&Connection) -> Result<(), String>) -> Result<(), String> {
    let account = account();
    if account.run == run { with_db(&app.state::<Db>(), change) } else { Ok(()) }
}
