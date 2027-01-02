//! The JSON lines Harness and the helper exchange: one command per line on stdin, one event per line on stdout.
//! Harness reads the events in `src-tauri/src/inbox/helper.rs` and `store.rs`.

use std::io::Write;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

/// What Harness sends. `request` numbers the answer.
#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct Command {
    pub request: i64,
    /// send, read, download or unlink.
    #[serde(rename = "type")]
    pub kind: String,
    pub conversation: String,
    pub text: String,
    pub messages: Vec<MessageToMarkRead>,
    pub service_data: String,
    pub message_id: String,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
pub struct MessageToMarkRead {
    pub id: String,
    pub service_data: String,
}

/// What the helper sends. `kind`: state, linked, update or answer. Empty fields are left out.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Event {
    #[serde(rename = "type")]
    pub kind: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub code: String,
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
    /// Whether the messages are older ones the phone sent after linking.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub history: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<Edit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub read_up_to: Vec<ReadUpTo>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

impl Event {
    pub fn update() -> Event {
        Event { kind: "update", ..Event::default() }
    }

    pub fn state(state: &str, error: &str) -> Event {
        Event { kind: "state", state: state.into(), error: error.into(), ..Event::default() }
    }

    /// Whether an update carries anything.
    pub fn is_empty_update(&self) -> bool {
        self.people.is_empty() && self.conversations.is_empty() && self.messages.is_empty() && self.edits.is_empty() && self.read_up_to.is_empty()
    }
}

/// Names an address. `placeholder`: a phone number, used only until a name is known.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Person {
    pub address: String,
    pub name: String,
    pub placeholder: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Conversation {
    pub address: String,
    pub name: String,
    pub group: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Message {
    pub conversation: String,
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
    /// What this helper needs to mark the message read or download its media; Harness gives it back unread.
    pub service_data: String,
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

/// The user read the conversation on another device, up to this time.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct ReadUpTo {
    pub conversation: String,
    pub at: i64,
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
        let written = serde_json::to_writer(&mut *to, event).map_err(std::io::Error::from).and_then(|_| writeln!(to)).and_then(|_| to.flush());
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
