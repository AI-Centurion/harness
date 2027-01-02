//! The inbox: people's messages from the services the user connects, for reading and replying in Harness. What it keeps
//! (store.rs) says nothing specific to one service. Each chat service has a helper program (helper.rs); Harness reads
//! Gmail (gmail.rs) and Outlook (outlook.rs) itself, with what email services share in email.rs. Claude reads a conversation (claude.rs) only when the user brings it in, and only the
//! user's Send button sends.

pub(crate) mod claude;
mod claude_prompt;
pub(crate) mod email;
pub(crate) mod gmail;
pub(crate) mod google_messages;
pub(crate) mod helper;
mod helper_build;
pub(crate) mod instagram;
mod media_file;
pub(crate) mod outgoing_files;
pub(crate) mod outlook;
mod sign_in_window;
pub(crate) mod store;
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

fn helpers() -> [&'static Helper; 3] {
    [&WHATSAPP, &GOOGLE_MESSAGES, &INSTAGRAM]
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
        outlook::start(app);
    }
}

const NOT_AN_EMAIL: &str = "This message is not an email.";

/// The linked account a conversation is in.
pub(crate) enum LinkedAccount {
    Chats(&'static Helper),
    Gmail,
    Outlook,
}

pub(crate) fn account_of(conversation: &Conversation) -> LinkedAccount {
    if let Some(helper) = helpers().into_iter().find(|h| h.service.id == conversation.service) {
        return LinkedAccount::Chats(helper);
    }
    if conversation.service == outlook::ID { LinkedAccount::Outlook } else { LinkedAccount::Gmail }
}

impl LinkedAccount {
    /// The service's name, as the user knows it.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            LinkedAccount::Chats(helper) => helper.name(),
            LinkedAccount::Gmail => gmail::NAME,
            LinkedAccount::Outlook => outlook::NAME,
        }
    }

    pub(crate) fn mark_read(&self, app: &AppHandle, conversation: &Conversation, messages: &[Message]) -> Result<(), String> {
        match self {
            LinkedAccount::Chats(helper) => helper.mark_read(conversation, messages),
            LinkedAccount::Gmail => gmail::mark_read(&app.state::<Db>(), messages),
            LinkedAccount::Outlook => outlook::mark_read(&app.state::<Db>(), messages),
        }
    }

    /// Sends a chat message. An email is answered with `send_reply`, which says to whom.
    pub(crate) fn send(&self, to: &Conversation, text: &str) -> Result<(), String> {
        match self {
            LinkedAccount::Chats(helper) => helper.send(to, text),
            LinkedAccount::Gmail | LinkedAccount::Outlook => Err("Reply to one of the conversation's emails.".into()),
        }
    }

    /// Replies to the email `message` of the thread `thread` as the user, to its sender only or to everyone it went to.
    pub(crate) fn send_reply(&self, app: &AppHandle, thread: &Conversation, message: &Message, text: &str, sender_only: bool) -> Result<(), String> {
        match self {
            LinkedAccount::Chats(_) => Err(NOT_AN_EMAIL.into()),
            LinkedAccount::Gmail => gmail::send_reply(app, thread, message, text, sender_only),
            LinkedAccount::Outlook => outlook::send_reply(app, thread, message, text, sender_only),
        }
    }

    /// Saves the email's attached file `part` in Downloads and shows it in Finder.
    pub(crate) fn save_attachment(&self, app: &AppHandle, message: &Message, part: &str) -> Result<(), String> {
        match self {
            LinkedAccount::Chats(_) => Err(NOT_AN_EMAIL.into()),
            LinkedAccount::Gmail => gmail::save_attachment(app, message, part),
            LinkedAccount::Outlook => outlook::save_attachment(app, message, part),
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
            LinkedAccount::Gmail => email_file(&gmail::download(app, message, index)?),
            LinkedAccount::Outlook => email_file(&outlook::download(app, message, index)?),
        }
    }
}

/// An email's attached file, ready to open. Email services give a file no type, only a name.
fn email_file(path: &std::path::Path) -> Result<MediaFile, String> {
    media_file::ready_to_open(path, "application/octet-stream", &path.to_string_lossy())
}

#[cfg(test)]
#[path = "inbox/linked_account_tests.rs"]
mod linked_account_tests;
