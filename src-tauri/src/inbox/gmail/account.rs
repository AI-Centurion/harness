//! How far signing in to Gmail is, and which sign-in the work in progress belongs to.

use std::sync::{LazyLock, Mutex, MutexGuard};

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use super::super::helper::Status;
use crate::{with_db, Db};

pub struct Account {
    pub status: Status,
    /// Counts sign-ins and sign-outs, so that what an earlier one started ends and saves nothing more.
    pub run: u64,
}

static ACCOUNT: LazyLock<Mutex<Account>> = LazyLock::new(|| Mutex::new(Account { status: with_state("unlinked", None), run: 0 }));

pub fn with_state(state: &str, error: Option<String>) -> Status {
    Status { state: state.into(), code: None, emoji: None, account: None, error }
}

pub fn account() -> MutexGuard<'static, Account> {
    ACCOUNT.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn status() -> Status {
    account().status.clone()
}

/// Shows `status`, unless `run` has ended; whether it has not.
pub fn show(run: u64, status: Status) -> bool {
    let mut account = account();
    let is_current = account.run == run;
    if is_current {
        account.status = status;
    }
    is_current
}

/// Starts a new run that shows `state`, unless the account is linked or being linked.
pub fn begin(state: &str) -> Option<u64> {
    let mut account = account();
    if account.status.state != "unlinked" {
        return None;
    }
    account.run += 1;
    account.status = with_state(state, None);
    Some(account.run)
}

/// Makes `change`, unless `run` has ended. Signing out waits for it, so nothing comes back after that.
pub fn save(app: &AppHandle, run: u64, change: impl FnOnce(&Connection) -> Result<(), String>) -> Result<(), String> {
    let account = account();
    if account.run == run { with_db(&app.state::<Db>(), change) } else { Ok(()) }
}
