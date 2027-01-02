//! What the helper sends: one JSON event per line on stdout.

use serde::Serialize;

/// `kind`: state, linked, update or answer. Empty fields at the top level are left out.
#[derive(Serialize, Default, Debug, Clone, PartialEq)]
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
    /// The messages are older ones, which open no tab.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub history: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub read_up_to: Vec<ReadUpTo>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

impl Event {
    pub fn update() -> Event {
        Event {
            kind: "update",
            ..Event::default()
        }
    }

    pub fn state(state: &str, error: &str) -> Event {
        Event {
            kind: "state",
            state: state.into(),
            error: error.into(),
            ..Event::default()
        }
    }

    pub fn answer(request: i64) -> Event {
        Event {
            kind: "answer",
            request,
            ..Event::default()
        }
    }

    pub fn is_empty_update(&self) -> bool {
        self.people.is_empty()
            && self.conversations.is_empty()
            && self.messages.is_empty()
            && self.read_up_to.is_empty()
    }
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Person {
    pub address: String,
    pub name: String,
    /// Always false: LinkedIn gives everyone a name.
    pub placeholder: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Conversation {
    pub address: String,
    /// Empty keeps the name Harness has.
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
    /// text, image, video, audio or document.
    pub kind: String,
    pub text: String,
    pub file_name: String,
    pub mime: String,
    /// Seconds since 1970.
    pub sent_at: i64,
    /// What `download` needs; empty for text.
    pub service_data: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct ReadUpTo {
    pub conversation: String,
    /// Seconds since 1970.
    pub at: i64,
}
