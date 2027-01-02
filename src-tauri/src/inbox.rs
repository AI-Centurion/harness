//! The inbox: people's messages from the services the user connects, for reading and replying in Harness. What it keeps
//! (store.rs) says nothing specific to one service. Each chat service has a helper program (helper.rs); Harness reads
//! Gmail (gmail.rs) and Microsoft Teams (teams.rs) itself. Claude reads a conversation (claude.rs) only when the user brings it in, and only the
//! user's Send button sends.

pub(crate) mod claude;
mod claude_prompt;
pub(crate) mod discord;
pub(crate) mod email;
pub(crate) mod gmail;
pub(crate) mod google_messages;
pub(crate) mod helper;
mod helper_build;
pub(crate) mod instagram;
pub(crate) mod linkedin;
mod media_file;
pub(crate) mod messenger;
pub(crate) mod outgoing_files;
mod sign_in_window;
pub(crate) mod store;
pub(crate) mod teams;
pub(crate) mod telegram;
pub(crate) mod whatsapp;

use std::path::Path;
use std::sync::LazyLock;

use tauri::{AppHandle, Manager};

use crate::{with_db, Db};
use helper::Helper;
use media_file::MediaFile;
use outgoing_files::OutgoingFiles;
use store::{Conversation, Message};

pub(crate) static WHATSAPP: LazyLock<Helper> = LazyLock::new(|| Helper::new(&whatsapp::WHATSAPP));
pub(crate) static GOOGLE_MESSAGES: LazyLock<Helper> =
    LazyLock::new(|| Helper::new(&google_messages::GOOGLE_MESSAGES));
pub(crate) static INSTAGRAM: LazyLock<Helper> = LazyLock::new(|| Helper::new(&instagram::INSTAGRAM));
pub(crate) static MESSENGER: LazyLock<Helper> = LazyLock::new(|| Helper::new(&messenger::MESSENGER));
pub(crate) static TELEGRAM: LazyLock<Helper> = LazyLock::new(|| Helper::new(&telegram::TELEGRAM));
pub(crate) static DISCORD: LazyLock<Helper> = LazyLock::new(|| Helper::new(&discord::DISCORD));
pub(crate) static LINKEDIN: LazyLock<Helper> = LazyLock::new(|| Helper::new(&linkedin::LINKEDIN));

fn helpers() -> [&'static Helper; 7] {
    [&WHATSAPP, &GOOGLE_MESSAGES, &INSTAGRAM, &MESSENGER, &TELEGRAM, &DISCORD, &LINKEDIN]
}

/// Whether messaging is on for this user (feature_flags.rs). While it is off, no service's helper program runs and Harness
/// shows nothing of any service.
pub(crate) struct MessagingEnabled(pub(crate) bool);

/// At Harness's start: starts the helpers of the linked accounts when messaging is `enabled`.
pub(crate) fn start(app: &AppHandle, enabled: bool) {
    app.manage(MessagingEnabled(enabled));
    let data = crate::commands::settings::data_dir(app).unwrap_or_else(|_| std::env::temp_dir().join("harness"));
    app.manage(OutgoingFiles::new(data.join("outgoing-files")));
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
        teams::start(app);
    }
}

/// The linked account a conversation is in.
pub(crate) enum LinkedAccount {
    Chats(&'static Helper),
    Gmail,
    Teams,
}

pub(crate) fn account_of(conversation: &Conversation) -> LinkedAccount {
    if conversation.service == teams::ID {
        return LinkedAccount::Teams;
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
            LinkedAccount::Teams => teams::NAME,
        }
    }

    pub(crate) fn mark_read(&self, app: &AppHandle, conversation: &Conversation, messages: &[Message]) -> Result<(), String> {
        match self {
            LinkedAccount::Chats(helper) => helper.mark_read(conversation, messages),
            LinkedAccount::Gmail => gmail::mark_read(&app.state::<Db>(), messages),
            LinkedAccount::Teams => teams::mark_read(&app.state::<Db>(), conversation),
        }
    }

    /// Sends a chat message. An email is answered with `gmail::send_reply`, which says to whom.
    pub(crate) fn send(&self, app: &AppHandle, to: &Conversation, text: &str) -> Result<(), String> {
        match self {
            LinkedAccount::Chats(helper) => helper.send(to, text),
            LinkedAccount::Teams => teams::send(app, to, text),
            LinkedAccount::Gmail => Err("Reply to one of the conversation's emails.".into()),
        }
    }

    /// Sends the file at `file` as `file_name`, with no caption. Only Google Messages sends files.
    pub(crate) fn send_file(&self, to: &Conversation, file: &Path, file_name: &str) -> Result<(), String> {
        match self {
            LinkedAccount::Chats(helper) if helper.service.id == google_messages::GOOGLE_MESSAGES.id => helper.send_file(to, file, file_name, ""),
            _ => Err(format!("Harness sends files only in Google Messages chats, not in {}.", self.name())),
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
            LinkedAccount::Teams => teams::download(app, from, message),
        }
    }
}

#[cfg(test)]
#[path = "inbox/linked_account_tests.rs"]
mod linked_account_tests;
