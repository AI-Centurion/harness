//! Installing a release on a click or automatically, and restarting into it.

use super::*;

/// Downloads and installs the version the upgrade button shows, then quits and opens it. Through the normal exit, so
/// the Exit hook in main.rs runs first; Tauri then relaunches the bundle at the path this process started from with
/// `open -n`.
/// A click while an update is under way, from the Mac or the phone, leaves that one to finish.
pub fn install(app: &AppHandle) -> Result<(), String> {
    let (version, notes) = {
        let mut state = lock(app);
        let State::Available { version, notes, .. } = &*state else {
            return match *state {
                State::Updating { .. } | State::Restarting { .. } => Ok(()),
                _ => Err("No newer version was found.".into()),
            };
        };
        let shown = (version.clone(), notes.clone());
        *state = State::Updating {
            version: version.clone(),
            downloaded: 0,
            size: None,
        };
        shown
    };
    match update(app, &version) {
        Ok(()) => {
            *lock(app) = State::Restarting { version };
            crate::startup_animation::skip_after_update();
            app.request_restart();
            Ok(())
        }
        Err(stop) => {
            let reason = stop.reason().to_string();
            eprintln!("Harness could not update itself: {reason}");
            *lock(app) = stopped(version, notes, stop);
            Err(reason)
        }
    }
}

/// Why an update stopped before it was installed.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Stop {
    /// The release is published but its download is not uploaded yet: trying again later may work.
    Later(String),
    Failed(String),
}

impl Stop {
    pub(super) fn reason(&self) -> &str {
        match self {
            Stop::Later(reason) | Stop::Failed(reason) => reason,
        }
    }
}

impl From<String> for Stop {
    fn from(reason: String) -> Self {
        Stop::Failed(reason)
    }
}

/// The upgrade button's state after an update of `version` stopped: a failure is kept, so the automatic update does
/// not try that version again; a download not uploaded yet is shown as waiting, and tried again.
pub(super) fn stopped(version: String, notes: Vec<Notes>, stop: Stop) -> State {
    match stop {
        Stop::Later(reason) => State::Available {
            version,
            notes,
            failed: None,
            waiting: Some(reason),
        },
        Stop::Failed(reason) => State::Available {
            version,
            notes,
            failed: Some(reason),
            waiting: None,
        },
    }
}

/// Quits and opens Harness again, through the same exit as an update, so the tmux sessions keep running. Not while an
/// update is under way: that one restarts by itself.
pub fn restart(app: &AppHandle) -> Result<(), String> {
    if matches!(
        *lock(app),
        State::Updating { .. } | State::Restarting { .. }
    ) {
        return Err("Harness is updating and restarts by itself when it is done.".into());
    }
    app.request_restart();
    Ok(())
}

/// Called by the Exit hook: waits for a swap under way and keeps any other from starting.
pub fn hold() {
    std::mem::forget(SWAP.lock().unwrap_or_else(|e| e.into_inner()));
}
