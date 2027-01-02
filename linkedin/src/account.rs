//! The linked account, as the helper's threads share it: its session, how to reach LinkedIn and Harness, and whether
//! the helper is ending.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::api::{Client, Pace};
use crate::exchange::Output;
use crate::session::Session;
use crate::{private_files, sync};

/// Where downloaded photos and files are kept, in the helper's folder.
pub const FILES_FOLDER: &str = "files";

pub struct Account {
    pub linkedin: Client,
    pub output: Output,
    pub folder: PathBuf,
    pub pace: Pace,
    session: Mutex<Option<Session>>,
    ending: Mutex<bool>,
    ending_changed: Condvar,
    syncing: AtomicBool,
    /// Told once the helper should end.
    ended: Sender<()>,
}

impl Account {
    pub fn new(
        linkedin: Client,
        output: Output,
        folder: PathBuf,
        pace: Pace,
        ended: Sender<()>,
    ) -> Arc<Account> {
        let session = Mutex::new(None);
        Arc::new(Account {
            linkedin,
            output,
            folder,
            pace,
            session,
            ending: Mutex::new(false),
            ending_changed: Condvar::new(),
            syncing: AtomicBool::new(false),
            ended,
        })
    }

    pub fn session(&self) -> Option<Session> {
        self.session.lock().unwrap().clone()
    }

    /// Takes `session` as the account's, and saves it.
    pub fn set_session(&self, session: Session) {
        let mut saved = self.session.lock().unwrap();
        self.linkedin.set_cookies(session.cookies.clone());
        session.save(&self.folder);
        *saved = Some(session);
    }

    /// Changes the session, with the cookies LinkedIn last set, and saves it.
    pub fn change_session(&self, change: impl FnOnce(&mut Session)) {
        let mut saved = self.session.lock().unwrap();
        if let Some(session) = saved.as_mut() {
            change(session);
            session.cookies = self.linkedin.cookies();
            session.save(&self.folder);
        }
    }

    /// Saves the cookies LinkedIn replaced, if it did.
    pub fn keep_replaced_cookies(&self) {
        if self.linkedin.take_cookies_replaced() {
            self.change_session(|_| {});
        }
    }

    /// Checks the inbox on a thread of its own from now on, unless it already does.
    pub fn start_syncing(self: &Arc<Self>) {
        if !self.syncing.swap(true, Ordering::SeqCst) {
            let account = self.clone();
            std::thread::spawn(move || sync::run(&account));
        }
    }

    /// Forgets the account: deletes its session and files, tells Harness `why` as `unlinked`, and ends the helper.
    /// Holds the session's lock while deleting, so a sync thread can't save the session again afterwards.
    pub fn sign_out(&self, why: &str) {
        let mut saved = self.session.lock().unwrap();
        *saved = None;
        Session::delete(&self.folder);
        drop(saved);
        private_files::remove_folder_if_present(&self.folder.join(FILES_FOLDER));
        self.output.state("unlinked", why);
        self.end();
    }

    /// Ends the helper.
    pub fn end(&self) {
        *self.ending.lock().unwrap() = true;
        self.ending_changed.notify_all();
        let _ = self.ended.send(());
    }

    pub fn is_ending(&self) -> bool {
        *self.ending.lock().unwrap()
    }

    /// Waits for `time`; false when the helper ends first.
    pub fn wait(&self, time: Duration) -> bool {
        let ending = self.ending.lock().unwrap();
        let (ending, _) = self
            .ending_changed
            .wait_timeout_while(ending, time, |ending| !*ending)
            .unwrap();
        !*ending
    }
}
