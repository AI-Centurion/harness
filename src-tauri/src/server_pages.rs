//! Opens the servers in a project's list; remote/phone_servers.rs does on a phone. One on a GitHub runner opens on this Mac at `http://<server>.localhost:<port>`:
//! this Mac listens there, on loopback only, and passes each request to the runner (listener.rs, exchange.rs). A name of
//! its own keeps a server's cookies from the other local servers, as a browser shares cookies between all ports of
//! `localhost`.

use axum::http::{header, HeaderMap, HeaderValue};
use tauri::{AppHandle, Manager};

use crate::db::{self, Server};
use crate::remote::{port_of, Remote};
use crate::{with_db, Db};

mod address;
mod exchange;
mod full_speed;
mod headers;
mod listener;
mod stop;
pub(crate) use address::*;
pub(crate) use exchange::exchange;
use full_speed::FullSpeedConnection;
use headers::*;
pub(crate) use listener::{port, Listener};
pub(crate) use stop::stop;

#[cfg(test)]
mod tests;
