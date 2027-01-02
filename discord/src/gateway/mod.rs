//! Discord's gateway: the live connection that brings new messages. It says hello, is identified (or resumes the last
//! session, so nothing sent meanwhile is lost), is kept alive with heartbeats, and hands each event on. A dropped
//! connection is tried again after a wait that doubles up to a minute; a rejected sign-in ends it.

mod outcome;
mod resume;
mod socket;
mod waits;

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::helper::Helper;
use crate::session::Token;
use outcome::Outcome;
use resume::Resume;
use socket::Socket;
pub use waits::Timing;
use waits::{jitter, sleep_unless_stopping};

pub enum GatewayEnd {
    /// The helper is stopping.
    Stopped,
    /// Discord no longer takes the sign-in.
    SignedOut,
}

/// Keeps the gateway connected until the helper stops or the sign-in is rejected, passing each dispatch's name and data
/// to `dispatch`.
pub fn run(helper: &Helper, token: &Token, timing: &Timing, dispatch: &mut dyn FnMut(&str, &Value)) -> Result<GatewayEnd, String> {
    let mut resume = Resume::default();
    let mut wait = timing.first_retry;
    loop {
        match connect_once(helper, token, &mut resume, dispatch) {
            Outcome::Stopped => return Ok(GatewayEnd::Stopped),
            Outcome::SignedOut => return Ok(GatewayEnd::SignedOut),
            Outcome::Fatal(why) => return Err(why),
            Outcome::Retry { why, fresh, lasted } => {
                if fresh {
                    resume = Resume::default();
                }
                if lasted {
                    wait = timing.first_retry;
                }
                helper.output.state("disconnected", &why);
                if !sleep_unless_stopping(helper, wait + jitter(wait / 4)) {
                    return Ok(GatewayEnd::Stopped);
                }
                wait = (wait * 2).min(timing.longest_retry);
            }
        }
    }
}

fn connect_once(helper: &Helper, token: &Token, resume: &mut Resume, dispatch: &mut dyn FnMut(&str, &Value)) -> Outcome {
    let mut socket = match Socket::connect(&resume.url(&helper.endpoints.gateway)) {
        Ok(socket) => socket,
        Err(why) => return Outcome::retry(why),
    };
    let started = Instant::now();
    let outcome = keep_up(helper, token, resume, &mut socket, dispatch);
    let lasted = started.elapsed() > Duration::from_secs(60);
    match outcome {
        Outcome::Retry { why, fresh, lasted: seen_ready } => {
            // 4000 keeps the session for resuming; 1000 would end it.
            socket.close(if fresh { 1000 } else { 4000 });
            Outcome::Retry { why, fresh, lasted: lasted || seen_ready }
        }
        other => {
            socket.close(1000);
            other
        }
    }
}

/// Runs one connection: hello, identify or resume, then heartbeats and events until it ends.
fn keep_up(helper: &Helper, token: &Token, resume: &mut Resume, socket: &mut Socket, dispatch: &mut dyn FnMut(&str, &Value)) -> Outcome {
    let interval = match wait_for_hello(helper, socket) {
        Ok(Some(interval)) => interval,
        Ok(None) => return Outcome::Stopped,
        Err(outcome) => return outcome,
    };
    if let Err(e) = socket.send(&resume.opening(token)) {
        return Outcome::of(e);
    }
    let mut next_beat = Instant::now() + jitter(interval);
    let mut acknowledged = true;
    let mut ready = false;
    loop {
        if helper.is_stopping() {
            return Outcome::Stopped;
        }
        if Instant::now() >= next_beat {
            if !acknowledged {
                return Outcome::Retry { why: "Discord stopped answering the connection's heartbeats.".into(), fresh: false, lasted: ready };
            }
            if let Err(e) = socket.send(&json!({ "op": 1, "d": resume.sequence })) {
                return Outcome::of(e);
            }
            acknowledged = false;
            next_beat = Instant::now() + interval;
        }
        let payload = match socket.read() {
            Ok(Some(payload)) => payload,
            Ok(None) => continue,
            Err(e) => return Outcome::of(e),
        };
        match payload["op"].as_i64() {
            Some(0) => {
                resume.note(&payload);
                let name = payload["t"].as_str().unwrap_or_default();
                ready |= name == "READY" || name == "RESUMED";
                dispatch(name, &payload["d"]);
            }
            Some(1) => next_beat = Instant::now(),
            Some(7) => return Outcome::Retry { why: "Discord asked Harness to reconnect.".into(), fresh: false, lasted: ready },
            Some(9) => {
                let resumable = payload["d"].as_bool().unwrap_or(false);
                return Outcome::Retry { why: "Discord ended the connection's session.".into(), fresh: !resumable, lasted: false };
            }
            Some(11) => acknowledged = true,
            _ => {}
        }
    }
}

/// The heartbeat interval from the gateway's hello; None when the helper stopped meanwhile.
fn wait_for_hello(helper: &Helper, socket: &mut Socket) -> Result<Option<Duration>, Outcome> {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(30) {
        if helper.is_stopping() {
            return Ok(None);
        }
        match socket.read() {
            Ok(Some(payload)) if payload["op"].as_i64() == Some(10) => {
                let millis = payload["d"]["heartbeat_interval"].as_u64().unwrap_or(41_250).max(1);
                return Ok(Some(Duration::from_millis(millis)));
            }
            Ok(_) => {}
            Err(e) => return Err(Outcome::of(e)),
        }
    }
    Err(Outcome::retry("Discord's gateway did not say hello."))
}
