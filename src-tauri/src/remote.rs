//! Lets a phone use the app, and the people the owner invites read it, from anywhere. This Mac keeps one WebSocket
//! open to its room on the relay (relay/), which runs on the owner's own Cloudflare account (own_relay.rs): the room is
//! named by this Mac's public key, and only this Mac can claim it. A browser opens the room's page, and talks to this Mac over an end-to-end Noise tunnel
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
mod relay_link;
mod full_speed;
pub mod own_relay;
mod tunnel;
mod rtc;
mod session;
pub(crate) mod phone_servers;
mod runner;
mod setup_gate;
mod call;
mod invoke;
mod terminal;
mod follow;
mod page;
mod usage;
pub use switches::*;
pub(crate) use keys::*;
pub use names::*;
pub use links::*;
pub use relay_link::*;
use full_speed::FullSpeed;
pub(crate) use runner::{link_for_runs, port_of, runner_access, ConnectedRunners, RunnerAccess};
use tunnel::*;
use session::*;
use setup_gate::*;
use call::*;
pub(crate) use invoke::*;
use terminal::*;
use follow::*;
use page::*;
pub use usage::{phone_usage, PhoneUsage};
use usage::*;

/// The relay this Mac's room is on, once the owner has set it up (own_relay.rs). Until then HARNESS_RELAY can name one
/// run with `wrangler dev`.
pub fn relay_origin(app: &AppHandle) -> Option<String> {
    with_db(&app.state::<Db>(), |c| Ok(own_relay::origin(c))).ok().flatten().or_else(|| std::env::var("HARNESS_RELAY").ok())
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
    /// The GitHub runners connected now, whose servers can be opened.
    pub(crate) runners: ConnectedRunners,
    /// The servers phones have open.
    phone_servers: phone_servers::Grants,
}

impl Default for Remote {
    fn default() -> Self {
        Remote { link: Mutex::default(), changed: watch::channel(()).0, moved: watch::channel(()).0, epoch: watch::channel(()).0, keys: OnceLock::new(), usage: Mutex::default(), runners: ConnectedRunners::default(), phone_servers: Default::default() }
    }
}

impl Remote {
    pub fn cut_off(&self) {
        self.epoch.send_replace(());
    }
}

#[cfg(test)]
mod tests;
