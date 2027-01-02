//! What every part of the helper shares.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::known::Known;
use crate::protocol::Output;
use crate::rest::{Endpoints, Rest};
use crate::session::{Session, SessionFile};

pub struct Helper {
    pub output: Output,
    /// Holds the session and the downloaded files.
    pub folder: PathBuf,
    pub endpoints: Endpoints,
    /// Discord's API as the signed-in user, once signed in.
    rest: Mutex<Option<Arc<Rest>>>,
    /// The sign-in the sign_in command accepted, for the start to take.
    handed_over: (Mutex<Option<Session>>, Condvar),
    pub known: Mutex<Known>,
    /// Set when the helper is to end: its input closed, or the account was disconnected.
    stopping: AtomicBool,
    /// Ends the helper: the process exits, a test records it.
    end: Box<dyn Fn() + Send + Sync>,
}

impl Helper {
    pub fn new(output: Output, folder: PathBuf, endpoints: Endpoints, end: Box<dyn Fn() + Send + Sync>) -> Helper {
        Helper {
            output,
            folder,
            endpoints,
            rest: Mutex::new(None),
            handed_over: (Mutex::new(None), Condvar::new()),
            known: Mutex::new(Known::default()),
            stopping: AtomicBool::new(false),
            end,
        }
    }

    pub fn session_file(&self) -> SessionFile {
        SessionFile::in_folder(&self.folder)
    }

    pub fn media_folder(&self) -> PathBuf {
        self.folder.join("media")
    }

    pub fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn rest(&self) -> Result<Arc<Rest>, String> {
        self.rest.lock().unwrap_or_else(|p| p.into_inner()).clone().ok_or_else(|| "Discord is not signed in yet.".to_string())
    }

    pub fn set_rest(&self, rest: Rest) {
        *self.rest.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(rest));
    }

    pub fn is_signed_in(&self) -> bool {
        self.rest.lock().unwrap_or_else(|p| p.into_inner()).is_some()
    }

    /// Passes the accepted sign-in to `wait_for_sign_in`.
    pub fn hand_over(&self, session: Session) {
        let (slot, ready) = &self.handed_over;
        *slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(session);
        ready.notify_all();
    }

    /// Waits until a sign_in command is accepted; None once the helper is stopping.
    pub fn wait_for_sign_in(&self) -> Option<Session> {
        let (slot, ready) = &self.handed_over;
        let mut session = slot.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            if let Some(taken) = session.take() {
                return Some(taken);
            }
            if self.is_stopping() {
                return None;
            }
            session = ready.wait_timeout(session, std::time::Duration::from_millis(500)).unwrap_or_else(|p| p.into_inner()).0;
        }
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// Tells the gateway and any wait to end.
    pub fn set_stopping(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.handed_over.1.notify_all();
    }

    /// Says why the account is not linked, and ends the helper.
    pub fn stop(&self, why: &str) {
        self.set_stopping();
        self.output.state("unlinked", why);
        (self.end)();
    }
}
