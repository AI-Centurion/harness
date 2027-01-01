//! The inbox: people's messages from the services the user connects, for reading and replying in Harness. What it keeps
//! (store.rs) says nothing specific to one service; WhatsApp (whatsapp.rs) is the only service so far. Claude drafts a
//! reply (draft.rs) only when asked, and only the user's Send button sends.

pub(crate) mod draft;
pub(crate) mod store;
pub(crate) mod whatsapp;

use tauri::{AppHandle, Manager};

/// Whether messaging is on for this user (feature_flags.rs). While it is off, no service's helper program runs and Harness
/// shows nothing of any service.
pub(crate) struct MessagingEnabled(pub(crate) bool);

/// At Harness's start: starts the connected services when messaging is `enabled`.
pub(crate) fn start(app: &AppHandle, enabled: bool) {
    app.manage(MessagingEnabled(enabled));
    whatsapp::start(app);
}
