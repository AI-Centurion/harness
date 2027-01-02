//! How far signing in to an email service is, and which sign-in the work in progress belongs to. Each service keeps one
//! `MailboxAccount`.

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

pub fn with_state(state: &str, error: Option<String>) -> Status {
    Status { state: state.into(), code: None, emoji: None, account: None, error }
}

/// The one account of an email service, shared by its threads.
pub struct MailboxAccount(LazyLock<Mutex<Account>>);

impl MailboxAccount {
    pub const fn new() -> MailboxAccount {
        MailboxAccount(LazyLock::new(|| Mutex::new(Account::unlinked())))
    }

    pub fn lock(&self) -> MutexGuard<'_, Account> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> Status {
        self.lock().status.clone()
    }

    /// `Account::show` on this account.
    pub fn show(&self, run: u64, status: Status) -> bool {
        self.lock().show(run, status)
    }

    /// `Account::begin` on this account.
    pub fn begin(&self, state: &str) -> Option<u64> {
        self.lock().begin(state)
    }

    /// Makes `change`, unless `run` has ended. Signing out waits for it, so nothing comes back after that.
    pub fn save(&self, app: &AppHandle, run: u64, change: impl FnOnce(&Connection) -> Result<(), String>) -> Result<(), String> {
        let account = self.lock();
        if account.run == run { with_db(&app.state::<Db>(), change) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::{with_state, Account};

    #[test]
    fn a_sign_in_that_was_cancelled_shows_nothing_more() {
        let mut account = Account::unlinked();
        let cancelled = account.begin("linking").unwrap();
        assert_eq!(account.begin("linking"), None, "one sign-in at a time");
        account.replace_run("unlinked");
        assert!(!account.show(cancelled, with_state("connected", None)));
        assert_eq!(account.status.state, "unlinked");
        let run = account.begin("linking").unwrap();
        assert!(account.show(run, with_state("connected", None)));
        assert_eq!(account.status.state, "connected");
    }
}
