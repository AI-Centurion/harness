//! What the helper keeps in memory about the account while it runs: enough to send, to notice changes of messages,
//! and to know which conversations' older messages were loaded.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use crate::exchange::Message;

#[derive(Default)]
pub struct AccountState {
    pub conversations: HashMap<String, ConversationInfo>,
    /// SIM payloads {1, 2 SIM number}, by the user's own participant ID on that SIM.
    pub sims: HashMap<String, (i64, i64)>,
    /// Messages seen, by the phone's message ID.
    pub messages: HashMap<String, KeptMessage>,
    /// Sends waiting for the phone's first record of their message, by temporary ID.
    pub awaiting_confirmation: HashMap<String, Sender<(Message, i64)>>,
    /// Sends the phone did not confirm in time, as Harness shows them, under the temporary ID that is also their ID in
    /// Harness, until the phone's first record of them arrives.
    pub late_confirmations: HashMap<String, KeptMessage>,
    /// The phone's database is syncing, or the conversations are being listed again: a "deleted" status then means
    /// nothing (PROTOCOL.md 11.4).
    pub syncing: bool,
    pub listing: bool,
    /// Conversations whose older messages were loaded since the helper started.
    pub history_loaded: HashSet<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ConversationInfo {
    /// The user's own participant ID in the conversation, needed to send.
    pub own_participant: String,
    pub unread: bool,
    /// The user's SIM payload from the conversation's participants, when settings gave none.
    pub own_sim: Option<(i64, i64)>,
}

/// What is kept of a message, to tell a change from a new message.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeptMessage {
    pub conversation: String,
    /// Its ID in Harness: the phone's, or the temporary one of a send the phone confirmed late.
    pub harness_id: String,
    pub sender: String,
    pub from_me: bool,
    pub status: i64,
    pub text: String,
    pub file_ready: bool,
    pub parts: usize,
    /// Microseconds since 1970.
    pub time: i64,
    pub deleted: bool,
}

impl AccountState {
    /// The SIM payload to send in `conversation` with.
    pub fn sim_for(&self, conversation: &ConversationInfo) -> Option<(i64, i64)> {
        self.sims
            .get(&conversation.own_participant)
            .copied()
            .or(conversation.own_sim)
    }

    /// The phone's ID of the message Harness knows as `harness_id`.
    pub fn phone_message(&self, harness_id: &str) -> Option<(&String, &KeptMessage)> {
        self.messages.get_key_value(harness_id).or_else(|| {
            self.messages
                .iter()
                .find(|(_, kept)| kept.harness_id == harness_id)
        })
    }
}
