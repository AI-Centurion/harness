//! What the live connection keeps between its items, its reopenings and the requests waiting for replies.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard};

use super::pings::PingState;
use crate::crypto::new_uuid;

/// The phone's answer to a request, or an update.
#[derive(Clone, Debug, Default)]
pub struct PhoneReply {
    pub unencrypted: Vec<u8>,
    /// The decrypted data; empty when there was none.
    pub decrypted: Vec<u8>,
}

/// How many acknowledgements are kept for the next round when a round fails.
const MOST_ACKNOWLEDGEMENTS: usize = 1024;
/// How many recent items are remembered to drop repeats.
const RECENT_ITEMS: usize = 8;

pub struct LiveState {
    /// The request ID of the live connection's header, kept across reopenings.
    pub header_request_id: String,
    waiting: Mutex<HashMap<String, Sender<PhoneReply>>>,
    acknowledgements: Mutex<Vec<String>>,
    /// The ID of the take-over request: updates answer it.
    running_session_id: Mutex<String>,
    recent: Mutex<VecDeque<(String, [u8; 32])>>,
    pub decryption_failures: AtomicU32,
    pub permission_errors: AtomicU32,
    /// After pairing: take over, list conversations, ping. While pairing, only replies to the pairing matter.
    pub running: AtomicBool,
    /// The relay accepted the live connection, so replies to requests can arrive on it.
    pub stream_open: AtomicBool,
    /// Set by the pings when the connection should be opened again.
    pub reconnect_wanted: AtomicBool,
    /// Another web client took over, so no updates come here.
    pub taken_over: AtomicBool,
    pings: Mutex<PingState>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl LiveState {
    pub fn new() -> LiveState {
        LiveState {
            header_request_id: new_uuid(),
            waiting: Mutex::default(),
            acknowledgements: Mutex::default(),
            running_session_id: Mutex::default(),
            recent: Mutex::default(),
            decryption_failures: AtomicU32::new(0),
            permission_errors: AtomicU32::new(0),
            running: AtomicBool::new(false),
            stream_open: AtomicBool::new(false),
            reconnect_wanted: AtomicBool::new(false),
            taken_over: AtomicBool::new(false),
            pings: Mutex::default(),
        }
    }

    /// Registers a request, before it is sent, so that its reply is not missed.
    pub fn expect_reply(&self, request_id: &str) -> Receiver<PhoneReply> {
        let (reply, replies) = channel();
        lock(&self.waiting).insert(request_id.to_string(), reply);
        replies
    }

    pub fn forget_reply(&self, request_id: &str) {
        lock(&self.waiting).remove(request_id);
    }

    /// Hands `reply` to the request waiting for it. False when none waits.
    pub fn deliver_reply(&self, request_id: &str, reply: PhoneReply) -> bool {
        match lock(&self.waiting).remove(request_id) {
            Some(waiting) => waiting.send(reply).is_ok(),
            None => false,
        }
    }

    /// Fails every waiting request, as the connection closed.
    pub fn fail_all_waiting(&self) {
        lock(&self.waiting).clear();
    }

    pub fn acknowledge(&self, delivery_id: String) {
        lock(&self.acknowledgements).push(delivery_id);
    }

    pub fn take_acknowledgements(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.acknowledgements))
    }

    /// Puts back the IDs of a failed round, keeping at most 1024.
    pub fn put_back_acknowledgements(&self, ids: Vec<String>) {
        let mut pending = lock(&self.acknowledgements);
        let mut all = ids;
        all.append(&mut pending);
        let extra = all.len().saturating_sub(MOST_ACKNOWLEDGEMENTS);
        all.drain(..extra);
        *pending = all;
    }

    pub fn pings(&self) -> MutexGuard<'_, PingState> {
        lock(&self.pings)
    }

    pub fn running_session_id(&self) -> String {
        lock(&self.running_session_id).clone()
    }

    /// A new running session ID, for a new take-over request.
    pub fn new_running_session_id(&self) -> String {
        let id = new_uuid();
        *lock(&self.running_session_id) = id.clone();
        id
    }

    /// True when the item was seen among the last few: the relay sometimes sends one again.
    pub fn is_repeat(&self, delivery_id: &str, data_hash: [u8; 32]) -> bool {
        let mut recent = lock(&self.recent);
        if recent
            .iter()
            .any(|(id, hash)| id == delivery_id && *hash == data_hash)
        {
            return true;
        }
        if recent.len() == RECENT_ITEMS {
            recent.pop_front();
        }
        recent.push_back((delivery_id.to_string(), data_hash));
        false
    }
}
