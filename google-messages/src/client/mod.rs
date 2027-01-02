//! The client: one paired web device of the phone, and everything its parts share.

pub mod relay_calls;
pub mod requests;
pub mod timing;
pub mod token;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::account::AccountState;
use crate::exchange::Output;
use crate::live::LiveState;
use crate::private_files;
use crate::session::Session;
use crate::sign_in::SignInState;
use crate::transport::Http;
pub use timing::Timing;

/// Where the files received and sent are kept, inside the service's folder.
pub const FILES_FOLDER: &str = "files";

pub struct Client {
    pub http: Arc<dyn Http>,
    pub output: Output,
    /// The service's folder: the session and the files.
    pub folder: PathBuf,
    pub timing: Timing,
    pub session: Mutex<Session>,
    /// The session belongs to a finished pairing, and is saved whenever it changes.
    pub paired: AtomicBool,
    pub live: LiveState,
    pub account: Mutex<AccountState>,
    pub sign_in: Mutex<SignInState>,
    /// Set when the helper is ending: the live connection and its rounds stop.
    pub stopping: AtomicBool,
    /// Tells the main loop that the helper is done.
    ended: Mutex<Sender<()>>,
    /// This client, for the threads it starts.
    me: Weak<Client>,
}

impl Client {
    pub fn new(
        http: Arc<dyn Http>,
        output: Output,
        folder: PathBuf,
        timing: Timing,
        session: Option<Session>,
        ended: Sender<()>,
    ) -> Arc<Client> {
        Arc::new_cyclic(|me| Client {
            me: me.clone(),
            http,
            output,
            folder,
            timing,
            paired: AtomicBool::new(session.is_some()),
            session: Mutex::new(session.unwrap_or_default()),
            live: LiveState::new(),
            account: Mutex::default(),
            sign_in: Mutex::default(),
            stopping: AtomicBool::new(false),
            ended: Mutex::new(ended),
        })
    }

    /// Runs `work` on a thread of its own.
    pub fn spawn(&self, work: impl FnOnce(&Client) + Send + 'static) {
        if let Some(me) = self.me.upgrade() {
            std::thread::spawn(move || work(&me));
        }
    }

    pub fn session(&self) -> MutexGuard<'_, Session> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn account(&self) -> MutexGuard<'_, AccountState> {
        self.account
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn sign_in_state(&self) -> MutexGuard<'_, SignInState> {
        self.sign_in
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// Saves the session if it belongs to a finished pairing.
    pub fn save_session(&self) {
        if self.paired.load(Ordering::SeqCst) {
            let session = self.session().clone();
            if let Err(e) = session.save(&self.folder) {
                log::error!("{e}");
            }
        }
    }

    /// Ends the helper quietly: the live connection closes and the main loop returns.
    pub fn end(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.live.fail_all_waiting();
        let _ = self
            .ended
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .send(());
    }

    /// Says why the account is not linked, and ends the helper.
    pub fn unlinked(&self, why: &str) {
        if !self.is_stopping() {
            self.output.state("unlinked", why);
        }
        self.end();
    }

    /// The session was rejected: forgets it and the files, and asks to sign in again.
    pub fn signed_out(&self, why: &str) {
        log::warn!("signed out: {why}");
        self.forget_account();
        self.unlinked(why);
    }

    /// Deletes the saved session and the files received and sent.
    pub fn forget_account(&self) {
        self.paired.store(false, Ordering::SeqCst);
        Session::delete(&self.folder);
        private_files::remove_folder_if_present(&self.folder.join(FILES_FOLDER));
    }
}

/// Milliseconds since 1970.
pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
