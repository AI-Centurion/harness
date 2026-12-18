//! Lets a phone use the app over Tailscale, and the people the owner invites read it: an HTTP server on this Mac's
//! Tailscale address serves the built UI, runs the window's own commands by name, and streams terminals over
//! WebSockets. It listens while phone access (the Pair phone dialog) or sharing (Settings, on unless switched off) is
//! on; the pairing token counts only while phone access is on, and invited people get in only while sharing is.
//!
//! Anyone holding the pairing token can type into terminals here, so every request is checked in `guard`.
//!
//! The same server also answers on 127.0.0.1, behind `tailscale serve`, which gives it an HTTPS address on this Mac's
//! tailnet name: a phone's browser installs a web app only from HTTPS. Tailscale holds and renews the certificate.
//! The Tailscale app on macOS proxies only to loopback, not to the Tailscale address or a Unix socket, hence the
//! loopback listener. Any process on this Mac can reach it and can send any Host and Origin, so for it those checks
//! only stop web pages (DNS rebinding, other sites); the token is what keeps other processes out.
//!
//! On the Tailscale address, Tailscale names the person and device behind each connection (`tailscale whois`), so
//! the owner can invite other people on the tailnet to read: see access.rs for who gets what.

use std::collections::HashMap;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, Path, Query, Request, State};
use axum::http::header::{CONTENT_TYPE, COOKIE, HOST, ORIGIN, SET_COOKIE};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use rusqlite::Connection;
use tauri::async_runtime::JoinHandle;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse, InvokeResponseBody};
use tauri::webview::InvokeRequest;
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

use crate::access::{self, Access, Caller, Decision, Listener, Peer, Verdict};
use crate::db::shared;
use crate::terminal::Terminals;
use crate::{db, with_db, Db};

mod address;
mod admit;
mod call;
mod guard;
mod https;
mod invoke;
mod page;
mod pair;
mod refresh;
mod server;
mod switches;
mod tailscale_cli;
mod terminal;
pub use address::*;
pub use admit::*;
use call::*;
use guard::*;
use https::*;
pub(crate) use invoke::*;
use page::*;
use pair::*;
pub use refresh::*;
use server::*;
pub use switches::*;
pub(crate) use tailscale_cli::*;
use terminal::*;

pub const PORT: u16 = 47615;
/// The port of the HTTPS address on the tailnet name: not 443, which the user may serve something else on.
const HTTPS_PORT: u16 = 47616;
/// What `tailscale serve` proxies the HTTPS address to.
const BACKEND: &str = "http://127.0.0.1:47615";
/// Where the Tailscale app keeps its command-line tool, for when `tailscale` is not on the PATH.
const TAILSCALE_APP: &str = "/Applications/Tailscale.app/Contents/MacOS/Tailscale";
/// Served without the token: Chrome fetches the web app manifest, and the icons it and notifications name, without cookies.
const PUBLIC: &[&str] = &[
    "/manifest.json",
    "/icon-192.png",
    "/icon-512.png",
    "/icon-maskable.png",
    "/badge-96.png",
];
/// How often the Tailscale address is looked up again, so the server follows Tailscale starting, stopping or
/// changing address. The Pair phone dialog also looks it up when it opens and every few seconds while open.
const RECHECK: Duration = Duration::from_secs(10);
/// Keys in the `settings` table.
pub const ON: &str = "remote_access";
/// Sharing with the people invited: on unless saved as "false".
pub const SHARING: &str = "tailnet_sharing";
pub const TOKEN: &str = "remote_token";
const COOKIE_NAME: &str = "harness_token";

pub struct Remote {
    server: Mutex<Running>,
    /// Bumped to close every open terminal socket: on a new token, and when the server stops.
    epoch: watch::Sender<()>,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            server: Mutex::default(),
            epoch: watch::channel(()).0,
        }
    }
}

#[derive(Default)]
struct Running {
    /// The address the server listens on; None when it is not running.
    ip: Option<Ipv4Addr>,
    /// Phone access as last applied, so switching it off closes the paired phones' terminals.
    phone: bool,
    task: Option<JoinHandle<()>>,
    error: Option<String>,
    /// This Mac's tailnet name while the HTTPS address is set up, and the loopback server behind it.
    https: Option<(String, JoinHandle<()>)>,
    /// Why there is no HTTPS address.
    https_error: Option<String>,
}

impl Remote {
    pub fn cut_off(&self) {
        self.epoch.send_replace(());
    }
}

#[cfg(test)]
mod tests;
