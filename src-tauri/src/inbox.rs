//! The inbox: people's messages from the services the user connects, for reading and replying in Harness. What it keeps
//! (store.rs) says nothing specific to one service; each service has a helper program (helper.rs). Claude reads a
//! conversation (claude.rs) only when the user brings it in, and only the user's Send button sends.

pub(crate) mod claude;
mod claude_prompt;
pub(crate) mod google_messages;
pub(crate) mod helper;
pub(crate) mod instagram;
mod sign_in_window;
pub(crate) mod store;
pub(crate) mod whatsapp;

use std::sync::LazyLock;

use tauri::{AppHandle, Manager};

use crate::{with_db, Db};
use helper::Helper;

pub(crate) static WHATSAPP: LazyLock<Helper> = LazyLock::new(|| Helper::new(&whatsapp::WHATSAPP));
pub(crate) static GOOGLE_MESSAGES: LazyLock<Helper> =
    LazyLock::new(|| Helper::new(&google_messages::GOOGLE_MESSAGES));
pub(crate) static INSTAGRAM: LazyLock<Helper> = LazyLock::new(|| Helper::new(&instagram::INSTAGRAM));

fn helpers() -> [&'static Helper; 3] {
    [&WHATSAPP, &GOOGLE_MESSAGES, &INSTAGRAM]
}

/// Whether messaging is on for this user (feature_flags.rs). While it is off, no service's helper program runs and Harness
/// shows nothing of any service.
pub(crate) struct MessagingEnabled(pub(crate) bool);

/// At Harness's start: starts the helpers of the linked accounts when messaging is `enabled`.
pub(crate) fn start(app: &AppHandle, enabled: bool) {
    app.manage(MessagingEnabled(enabled));
    if let Err(e) = with_db(&app.state::<Db>(), store::create_tables) {
        eprintln!("Could not make the inbox's tables: {e}");
    }
    for helper in helpers() {
        if helper.is_linked(app) {
            helper.start(app);
        }
    }
}

/// The helper of the service a conversation is in.
pub(crate) fn helper_of(conversation: &store::Conversation) -> &'static Helper {
    helpers().into_iter().find(|h| h.service.id == conversation.service).expect("only a service's helper saves conversations")
}
