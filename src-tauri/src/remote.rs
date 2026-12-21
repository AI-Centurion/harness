//! Lets a phone use the app, and the people the owner invites read it, from anywhere. This Mac keeps one WebSocket
//! open to its room on the relay (relay/, at relay.ai-centurion.io or on the owner's own Cloudflare account): the room is named by this Mac's public key, and
//! only this Mac can claim it. A browser opens the room's page, and talks to this Mac over an end-to-end Noise tunnel
//! carried by the relay, which sees only encrypted frames. Through the tunnel the browser fetches the built UI, runs
//! the window's own commands by name and streams terminals.
//!
//! Each tunnel starts with a Noise IK handshake in which the browser proves it holds its device key: `access::admit`
//! gives it access by that key. The link runs while phone access (the Pair phone dialog) or sharing (Settings, on
//! unless switched off) is on; invited people get in only while sharing is.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use rusqlite::Connection;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse, InvokeResponseBody};
use tauri::webview::InvokeRequest;
use tauri::{AppHandle, Manager};
use tokio::sync::{mpsc, watch};

use crate::access::{self, Access, Caller, Decision, Peer, Verdict};
use crate::db::shared;
use crate::terminal::Terminals;
use crate::{db, with_db, Db};

mod switches;
mod keys;
mod names;
mod links;
mod build_link;
mod relay_link;
pub mod own_relay;
mod tunnel;
mod rtc;
mod session;
mod setup_gate;
mod call;
mod invoke;
mod terminal;
mod page;
mod usage;
pub use switches::*;
pub(crate) use keys::*;
pub use names::*;
pub use links::*;
pub(crate) use build_link::*;
pub use relay_link::*;
use tunnel::*;
use session::*;
use setup_gate::*;
use call::*;
pub(crate) use invoke::*;
use terminal::*;
use page::*;
pub use usage::{phone_usage, PhoneUsage};
use usage::*;

/// The shared relay. HARNESS_RELAY replaces it, for a relay run with `wrangler dev`.
pub fn shared_relay_origin() -> String {
    std::env::var("HARNESS_RELAY").unwrap_or_else(|_| "https://relay.ai-centurion.io".into())
}

/// The relay this Mac's room is on: the owner's own (own_relay.rs) when set up, else the shared one.
pub fn relay_origin(app: &AppHandle) -> String {
    with_db(&app.state::<Db>(), |c| Ok(own_relay::origin(c))).ok().flatten().unwrap_or_else(shared_relay_origin)
}

/// Keys in the `settings` table.
pub const ON: &str = "remote_access";
/// Sharing with the people invited: on unless saved as "false".
pub const SHARING: &str = "sharing";

pub struct Remote {
    /// The link to the relay, as the Pair phone dialog and Settings show it.
    link: Mutex<LinkStatus>,
    /// Bumped to make the link read the switches again.
    changed: watch::Sender<()>,
    /// Bumped to make the link connect again, to the relay now in use.
    moved: watch::Sender<()>,
    /// Bumped to close every tunnel: as phone access or sharing goes off, and when a device is removed.
    epoch: watch::Sender<()>,
    keys: OnceLock<Arc<Keys>>,
    /// The relay's last usage report, for the usage panel's phone lines.
    usage: Mutex<Option<Report>>,
}

impl Default for Remote {
    fn default() -> Self {
        Remote { link: Mutex::default(), changed: watch::channel(()).0, moved: watch::channel(()).0, epoch: watch::channel(()).0, keys: OnceLock::new(), usage: Mutex::default() }
    }
}

impl Remote {
    pub fn cut_off(&self) {
        self.epoch.send_replace(());
    }
}

#[cfg(test)]
mod tests;
