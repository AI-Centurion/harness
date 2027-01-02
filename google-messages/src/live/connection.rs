//! Opening the live connection, reading it, and reconnecting (PROTOCOL.md 9.1, 9.6 and 9.7).

use std::sync::atomic::Ordering;
use std::time::Instant;

use super::deliveries::{OldDeliveries, handle_item};
use super::framing::{ItemReader, Next};
use crate::client::Client;
use crate::client::relay_calls::GoogleCall;
use crate::client::token::TokenProblem;
use crate::transport::addresses::RECEIVE_MESSAGES;
use crate::wire::Message;

pub const SESSION_REJECTED: &str =
    "Google Messages no longer accepts this computer. Sign in again.";

/// How one opening of the connection ended.
enum Closed {
    /// Items came, then it closed.
    AfterItems,
    /// It failed before any item came.
    Failed(String),
    /// The session was rejected.
    Rejected,
}

/// Keeps the live connection open until the helper stops or the session is rejected.
pub fn keep_connected(client: &Client) {
    let mut failures = 0u32;
    let mut first = true;
    let mut down_since: Option<Instant> = None;
    while !client.is_stopping() {
        let take_over =
            first || down_since.is_some_and(|since| since.elapsed() > client.timing.down_long);
        let closed = open_and_read(client, take_over, &mut down_since);
        client.live.stream_open.store(false, Ordering::SeqCst);
        client.live.fail_all_waiting();
        if client.is_stopping() {
            return;
        }
        match closed {
            Closed::Rejected => {
                client.signed_out(SESSION_REJECTED);
                return;
            }
            Closed::AfterItems => {
                first = false;
                failures = 0;
            }
            Closed::Failed(why) => {
                log::warn!("the live connection failed: {why}");
                failures += 1;
            }
        }
        down_since.get_or_insert_with(Instant::now);
        if client.live.running.load(Ordering::SeqCst) {
            client.output.state("connecting", "");
        }
        let wait = if failures <= 1 {
            client.timing.reconnect_first
        } else {
            client.timing.reconnect_step * failures
        };
        if !super::pings::sleep_unless_stopping(client, wait) {
            return;
        }
    }
}

fn open_and_read(client: &Client, take_over: bool, down_since: &mut Option<Instant>) -> Closed {
    if client.paired.load(Ordering::SeqCst) {
        match client.refresh_token_if_due() {
            Err(TokenProblem::SignedOut) => return Closed::Rejected,
            Err(TokenProblem::Failed(why)) => return Closed::Failed(why),
            Ok(()) => {}
        }
    }
    let header = client.request_header(&client.live.header_request_id);
    let body = Message::new(4)
        .message(1, header)
        .message(4, Message::new(2).message(2, Message::new(0)));
    let request = client.http_request(&GoogleCall::post_json(RECEIVE_MESSAGES, &body));
    let stream = match client.http.open(request) {
        Ok(stream) => stream,
        Err(why) => return Closed::Failed(why),
    };
    match stream.status {
        401 | 403 => return Closed::Rejected,
        status if status >= 400 => return Closed::Failed(format!("status {status}")),
        _ => {}
    }
    client.live.reconnect_wanted.store(false, Ordering::SeqCst);
    client.live.stream_open.store(true, Ordering::SeqCst);
    let mut items = ItemReader::new(stream.body);
    let mut old = OldDeliveries::default();
    let mut any_item = false;
    loop {
        let next = items.next();
        if client.is_stopping() {
            return Closed::AfterItems;
        }
        match next {
            Ok(Next::Item(item)) => {
                if !any_item {
                    any_item = true;
                    *down_since = None;
                    on_first_item(client, take_over);
                }
                handle_item(client, &item, &mut old);
            }
            Ok(Next::End) => break,
            Err(e) if !any_item => return Closed::Failed(e.to_string()),
            Err(e) => {
                log::warn!("the live connection stopped: {e}");
                break;
            }
        }
        if client.live.reconnect_wanted.swap(false, Ordering::SeqCst) {
            break;
        }
    }
    if any_item {
        Closed::AfterItems
    } else {
        Closed::Failed("the connection closed at once".into())
    }
}

/// Once items flow: connected, and the steps that follow each connection.
fn on_first_item(client: &Client, take_over: bool) {
    if !client.live.running.load(Ordering::SeqCst) {
        return;
    }
    super::connected(client);
    client.spawn(move |client| super::take_over::after_connecting(client, take_over, 0));
}
