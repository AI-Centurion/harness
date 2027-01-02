//! The JSON lines Harness and the helper exchange: one command per line on stdin, one event per line on stdout.
//! Harness reads the events in `src-tauri/src/inbox/helper.rs` and `store.rs`.

use std::io::Write;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

/// What Harness sends. `request` numbers the answer. It has no Debug, as `token` is the account's sign-in.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Command {
    pub request: i64,
    /// sign_in, send, read, download or unlink.
    #[serde(rename = "type")]
    pub kind: String,
    pub conversation: String,
    pub text: String,
    pub message_id: String,
    pub service_data: String,
    /// With read: the messages the user has now read.
    pub messages: Vec<ReadMessage>,
    /// With sign_in: the token Discord's web page keeps once the user has signed in.
    pub token: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ReadMessage {
    pub id: String,
}

/// What the helper sends. `kind`: state, linked, update or answer. Empty fields are left out.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub account: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub error: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub request: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<Person>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conversations: Vec<Conversation>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<Message>,
    /// Whether the messages are older ones, fetched rather than arriving now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub history: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<Edit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub read_up_to: Vec<ReadUpTo>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mutes: Vec<Mute>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

impl Event {
    pub fn update() -> Event {
        Event { kind: "update", ..Event::default() }
    }

    pub fn history() -> Event {
        Event { history: true, ..Event::update() }
    }

    pub fn state(state: &str, error: &str) -> Event {
        Event { kind: "state", state: state.into(), error: error.into(), ..Event::default() }
    }

    pub fn answer(request: i64, error: &str) -> Event {
        Event { kind: "answer", request, error: error.into(), ..Event::default() }
    }

    /// Whether an update carries anything.
    pub fn is_empty_update(&self) -> bool {
        self.people.is_empty()
            && self.conversations.is_empty()
            && self.messages.is_empty()
            && self.edits.is_empty()
            && self.read_up_to.is_empty()
            && self.mutes.is_empty()
    }

}

/// Names a Discord user by their ID.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Person {
    pub address: String,
    pub name: String,
    pub placeholder: bool,
}

/// A direct message, a group message or a server channel, at its channel ID.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Conversation {
    pub address: String,
    pub name: String,
    pub group: bool,
    /// Whether Discord mutes it: Harness mutes a conversation it had not seen when Discord has it muted.
    pub muted: Option<bool>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Message {
    pub conversation: String,
    /// Discord's message ID; a message's second and later attachments add `.1`, `.2` and so on.
    pub id: String,
    pub sender: String,
    pub from_me: bool,
    pub read: bool,
    /// text, image, video, audio, document, sticker or other.
    pub kind: String,
    pub text: String,
    pub file_name: String,
    pub mime: String,
    /// Seconds since 1970.
    pub sent_at: i64,
    /// Which of the message's attachments the file is, for download.
    pub service_data: String,
    /// Whether it opens the conversation's tab: every message in a direct or group message, only a mention of the user
    /// in a server.
    pub opens_tab: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Edit {
    pub conversation: String,
    pub id: String,
    pub sender: String,
    pub from_me: bool,
    pub text: String,
    pub deleted: bool,
}

/// The user read the conversation in Discord, up to this time.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct ReadUpTo {
    pub conversation: String,
    pub at: i64,
}

/// The user muted or unmuted the conversation, or its server, in Discord.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Mute {
    pub conversation: String,
    pub muted: bool,
}

/// Where events go, one JSON line each: stdout in the helper, a buffer in tests.
#[derive(Clone)]
pub struct Output(Arc<Mutex<Box<dyn Write + Send>>>);

impl Output {
    pub fn new(to: impl Write + Send + 'static) -> Output {
        Output(Arc::new(Mutex::new(Box::new(to))))
    }

    pub fn emit(&self, event: &Event) {
        let mut to = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let written = serde_json::to_writer(&mut *to, event)
            .map_err(std::io::Error::from)
            .and_then(|_| writeln!(to))
            .and_then(|_| to.flush());
        if let Err(e) = written {
            log::error!("could not write an event: {e}");
        }
    }

    pub fn state(&self, state: &str, error: &str) {
        self.emit(&Event::state(state, error));
    }

    /// Sends an update unless it is empty.
    pub fn update(&self, update: Event) {
        if !update.is_empty_update() {
            self.emit(&update);
        }
    }
}
