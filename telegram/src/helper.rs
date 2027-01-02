//! What every part of the helper shares.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

use tokio::sync::Notify;

use crate::protocol::Output;

/// How far signing in has come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LinkStep {
    /// Showing QR codes until the phone scans one.
    Scanning,
    /// The phone scanned the code; waiting for the two-step password.
    Password,
    SignedIn,
}

pub struct Helper<A> {
    pub output: Output,
    pub account: A,
    /// Holds the session and the downloaded files.
    pub folder: PathBuf,
    link_step: Mutex<LinkStep>,
    /// This account's address, once signed in.
    pub own: OnceLock<String>,
    /// Told when the right two-step password was given.
    pub password_accepted: Notify,
    /// Ends the helper: the process exits, a test records it.
    end: Box<dyn Fn() + Send + Sync>,
}

impl<A> Helper<A> {
    pub fn new(output: Output, account: A, folder: PathBuf, end: Box<dyn Fn() + Send + Sync>) -> Helper<A> {
        Helper { output, account, folder, link_step: Mutex::new(LinkStep::Scanning), own: OnceLock::new(), password_accepted: Notify::new(), end }
    }

    fn step(&self) -> MutexGuard<'_, LinkStep> {
        self.link_step.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn link_step(&self) -> LinkStep {
        *self.step()
    }

    pub fn set_link_step(&self, step: LinkStep) {
        *self.step() = step;
    }

    /// Says why the account is not linked, and ends the helper.
    pub fn stop(&self, why: &str) {
        self.output.state("unlinked", why);
        (self.end)();
    }
}
