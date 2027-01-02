//! Pinging the phone, to notice when it is off or offline while the connection is fine (PROTOCOL.md 9.4).

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::client::Client;
use crate::client::requests::PhoneRequest;
use crate::wire::Message;

const PING: i64 = 22;
/// Missed pings in a row before taking over again, reconnecting, and telling the user (after the first ping).
const MISSES_BEFORE_TAKING_OVER: u32 = 2;
const MISSES_BEFORE_RECONNECTING: u32 = 3;
const MISSES_BEFORE_TELLING: u32 = 4;
/// The wait after missed pings doubles up to this many times the first.
const LONGEST_RETRY_FACTOR: u32 = 64;

pub const PHONE_NOT_ANSWERING: &str =
    "Your phone is not answering. Check that it is on and online.";

#[derive(Default)]
pub struct PingState {
    missed: u32,
    /// Some ping got a reply since the helper started.
    answered_once: bool,
    told_user: bool,
}

/// Pings regularly until the helper stops. Runs on its own thread once the account is linked.
pub fn keep_pinging(client: &Client) {
    while !client.is_stopping() {
        let missed = client.live.pings().missed;
        let wait = match missed {
            0 => client.timing.ping_interval,
            n => client.timing.missed_ping_retry * 2u32.pow(n - 1).min(LONGEST_RETRY_FACTOR),
        };
        if !sleep_unless_stopping(client, wait) {
            return;
        }
        ping(client, client.timing.ping_reply);
    }
}

/// Pings at once, as a request the user made is slow, on a thread of its own.
pub fn ping_for_slow_request(client: &Client) {
    client.spawn(|client| ping(client, client.timing.slow_ping_reply));
}

/// Pings the phone and waits up to `wait` for any reply.
pub fn ping(client: &Client, wait: Duration) {
    let request = PhoneRequest::new(PING, Some(Message::new(2).boolean(2, true)));
    let replies = client.live.expect_reply(&request.request_id);
    let answered = client.send_to_phone(&request).is_ok() && replies.recv_timeout(wait).is_ok();
    client.live.forget_reply(&request.request_id);
    if !answered && !client.is_stopping() {
        missed_ping(client);
    }
}

fn missed_ping(client: &Client) {
    let (missed, tell) = {
        let mut pings = client.live.pings();
        pings.missed += 1;
        let tell =
            !pings.told_user && (!pings.answered_once || pings.missed >= MISSES_BEFORE_TELLING);
        pings.told_user |= tell;
        (pings.missed, tell)
    };
    log::warn!("the phone missed {missed} pings in a row");
    if tell {
        client.output.state("disconnected", PHONE_NOT_ANSWERING);
    }
    if missed == MISSES_BEFORE_TAKING_OVER {
        super::take_over::take_over(client);
    }
    if missed == MISSES_BEFORE_RECONNECTING {
        client.live.reconnect_wanted.store(true, Ordering::SeqCst);
    }
}

/// Anything from the phone clears the missed pings, and says so if the user was told it was not answering.
pub fn heard_from_phone(client: &Client) {
    let was_told = {
        let mut pings = client.live.pings();
        let was_told = pings.told_user;
        *pings = PingState {
            missed: 0,
            answered_once: true,
            told_user: false,
        };
        was_told
    };
    if was_told {
        super::connected(client);
    }
}

/// Sleeps for `wait` in short steps. False when the helper is stopping.
pub fn sleep_unless_stopping(client: &Client, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if client.is_stopping() {
            return false;
        }
        std::thread::sleep((until - Instant::now()).min(Duration::from_millis(200)));
    }
    !client.is_stopping()
}
