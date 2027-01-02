//! The inbox: people's messages from the services the user connects, for reading and replying in Harness. What it keeps
//! (store.rs) says nothing specific to one service. Most chat services have a helper program (helper.rs); Harness reads
//! Gmail (gmail.rs) and the Mac's Messages app (iphone_messages.rs) itself. Claude reads a conversation (claude.rs) only when the user brings it in, and only the
//! user's Send button sends.

mod account;
pub(crate) mod claude;
mod claude_prompt;
pub(crate) mod email;
pub(crate) mod gmail;
pub(crate) mod google_messages;
pub(crate) mod helper;
mod helper_build;
pub(crate) mod instagram;
pub(crate) mod iphone_messages;
mod media_file;
mod sign_in_window;
pub(crate) mod store;
pub(crate) mod whatsapp;

use std::sync::LazyLock;

use tauri::{AppHandle, Manager};

use crate::{with_db, Db};
use helper::Helper;
use media_file::MediaFile;
use store::{Conversation, Message};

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

/// At Harness's start: starts reading the linked accounts when messaging is `enabled`.
pub(crate) fn start(app: &AppHandle, enabled: bool) {
    app.manage(MessagingEnabled(enabled));
    if let Err(e) = with_db(&app.state::<Db>(), store::create_tables) {
        eprintln!("Could not make the inbox's tables: {e}");
    }
    for helper in helpers() {
        if helper.is_linked(&app.state::<Db>()) {
            helper.start(app);
        }
    }
    if enabled {
        gmail::start(app);
        iphone_messages::start(app);
    }
}

/// The linked account a conversation is in.
pub(crate) enum LinkedAccount {
    Chats(&'static Helper),
    Gmail,
    IPhoneMessages,
}

pub(crate) fn account_of(conversation: &Conversation) -> LinkedAccount {
    if conversation.service == iphone_messages::ID {
        return LinkedAccount::IPhoneMessages;
    }
    let helper = helpers().into_iter().find(|h| h.service.id == conversation.service);
    helper.map_or(LinkedAccount::Gmail, LinkedAccount::Chats)
}

impl LinkedAccount {
    /// The service's name, as the user knows it.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            LinkedAccount::Chats(helper) => helper.name(),
            LinkedAccount::Gmail => gmail::NAME,
            LinkedAccount::IPhoneMessages => iphone_messages::NAME,
        }
    }

    pub(crate) fn mark_read(&self, app: &AppHandle, conversation: &Conversation, messages: &[Message]) -> Result<(), String> {
        match self {
            LinkedAccount::Chats(helper) => helper.mark_read(conversation, messages),
            LinkedAccount::Gmail => gmail::mark_read(&app.state::<Db>(), messages),
            // Messages' database is not written to, so the chat is read in Harness only.
            LinkedAccount::IPhoneMessages => Ok(()),
        }
    }

    /// Sends a chat message. An email is answered with `gmail::send_reply`, which says to whom.
    pub(crate) fn send(&self, app: &AppHandle, to: &Conversation, text: &str) -> Result<(), String> {
        match self {
            LinkedAccount::Chats(helper) => helper.send(to, text),
            LinkedAccount::Gmail => Err("Reply to one of the conversation's emails.".into()),
            LinkedAccount::IPhoneMessages => iphone_messages::send(app, to, text),
        }
    }

    /// The message's file `index` on this Mac; a chat message has one at most.
    pub(crate) fn download(&self, app: &AppHandle, from: &Conversation, message: &Message, index: usize) -> Result<MediaFile, String> {
        match self {
            LinkedAccount::Chats(helper) => helper.download(from, message),
            LinkedAccount::Gmail => {
                let path = gmail::download(app, message, index)?;
                // Gmail's files come with no type, only a name.
                media_file::ready_to_open(&path, "application/octet-stream", &path.to_string_lossy())
            }
            LinkedAccount::IPhoneMessages => iphone_messages::download(app, message),
        }
    }
}
