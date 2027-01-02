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

impl Account {
    pub fn unlinked() -> Account {
        Account { status: with_state("unlinked", None), run: 0 }
    }

    /// Shows `status`, unless `run` has ended; whether it has not.
    pub fn show(&mut self, run: u64, status: Status) -> bool {
        let is_current = self.run == run;
        if is_current {
            self.status = status;
        }
        is_current
    }

    /// Starts a new run that shows `state`, unless the account is linked or being linked.
    pub fn begin(&mut self, state: &str) -> Option<u64> {
        if self.status.state != "unlinked" {
            return None;
        }
        self.replace_run(state);
        Some(self.run)
    }

    /// Ends the run there is for a new one, which shows `state`.
    pub fn replace_run(&mut self, state: &str) {
        self.run += 1;
        self.status = with_state(state, None);
    }
}

static ACCOUNT: LazyLock<Mutex<Account>> = LazyLock::new(|| Mutex::new(Account::unlinked()));

pub fn with_state(state: &str, error: Option<String>) -> Status {
    Status { state: state.into(), code: None, emoji: None, password_hint: None, account: None, error }
}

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
