//! Discord's gateway: the live connection that brings new messages. It says hello, is identified (or resumes the last
//! session, so nothing sent meanwhile is lost), is kept alive with heartbeats, and hands each event on. A dropped
//! connection is tried again after a wait that doubles up to a minute; a rejected sign-in ends it.

mod socket;

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::helper::Helper;
use crate::session::Token;
use socket::{Ended, Socket};

/// What the connection waits between tries.
#[derive(Clone)]
pub struct Timing {
    pub first_retry: Duration,
    pub longest_retry: Duration,
}

impl Timing {
    pub fn discord() -> Timing {
        Timing { first_retry: Duration::from_secs(1), longest_retry: Duration::from_secs(60) }
    }
}

pub enum GatewayEnd {
    /// The helper is stopping.
    Stopped,
    /// Discord no longer takes the sign-in.
    SignedOut,
}

/// What resuming the last session needs.
#[derive(Default)]
struct Resume {
    session_id: String,
    url: String,
    sequence: Option<i64>,
}

/// How one connection ended.
enum Outcome {
    Stopped,
    SignedOut,
    /// Discord refused in a way no retry mends.
    Fatal(String),
    /// Try again; `fresh`: start a new session rather than resume. `lasted`: whether it was up long enough to count as
    /// working, which starts the waits between tries afresh.
    Retry { why: String, fresh: bool, lasted: bool },
}

/// Close codes after which the session cannot be resumed: invalid sequence, session timed out.
const FRESH_SESSION_CODES: [u16; 2] = [4007, 4009];
/// Authentication failed.
const SIGNED_OUT_CODE: u16 = 4004;
/// Close codes a user account should never see, which no retry mends: invalid API version, invalid intents and the like.
const FATAL_CODES: [u16; 5] = [4010, 4011, 4012, 4013, 4014];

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
    let url = if resume.url.is_empty() { helper.endpoints.gateway.clone() } else { with_query(&resume.url, &helper.endpoints.gateway) };
    let mut socket = match Socket::connect(&url) {
        Ok(socket) => socket,
        Err(why) => return Outcome::Retry { why, fresh: false, lasted: false },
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
    let opening = match (&resume.sequence, resume.session_id.is_empty()) {
        (Some(sequence), false) => json!({ "op": 6, "d": { "token": token.secret(), "session_id": resume.session_id, "seq": sequence } }),
        _ => identify(token),
    };
    if let Err(e) = socket.send(&opening) {
        return retry_after(e);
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
                return retry_after(e);
            }
            acknowledged = false;
            next_beat = Instant::now() + interval;
        }
        let payload = match socket.read() {
            Ok(Some(payload)) => payload,
            Ok(None) => continue,
            Err(e) => return retry_after(e),
        };
        match payload["op"].as_i64() {
            Some(0) => {
                if let Some(s) = payload["s"].as_i64() {
                    resume.sequence = Some(s);
                }
                let name = payload["t"].as_str().unwrap_or_default();
                if name == "READY" {
                    resume.session_id = payload["d"]["session_id"].as_str().unwrap_or_default().into();
                    resume.url = payload["d"]["resume_gateway_url"].as_str().unwrap_or_default().into();
                }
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
            Err(e) => return Err(retry_after(e)),
        }
    }
    Err(Outcome::Retry { why: "Discord's gateway did not say hello.".into(), fresh: false, lasted: false })
}

/// What a user's browser sends to start a session. No presence: the user's own status stays as they set it.
fn identify(token: &Token) -> Value {
    json!({
        "op": 2,
        "d": {
            "token": token.secret(),
            "properties": { "os": "Mac OS X", "browser": "Safari", "device": "", "browser_user_agent": crate::rest::USER_AGENT },
            "compress": false,
        }
    })
}

fn retry_after(ended: Ended) -> Outcome {
    match ended {
        Ended::Closed(Some(SIGNED_OUT_CODE)) => Outcome::SignedOut,
        Ended::Closed(Some(code)) if FATAL_CODES.contains(&code) => Outcome::Fatal(format!("Discord refused the gateway connection (code {code}).")),
        Ended::Closed(Some(code)) => Outcome::Retry { why: format!("Discord closed the connection (code {code})."), fresh: FRESH_SESSION_CODES.contains(&code), lasted: false },
        Ended::Closed(None) => Outcome::Retry { why: "Discord closed the connection.".into(), fresh: false, lasted: false },
        Ended::Failed(why) => Outcome::Retry { why, fresh: false, lasted: false },
    }
}

/// The resume address with the query of the first address, as Discord's resume_gateway_url comes without one.
fn with_query(resume_url: &str, gateway: &str) -> String {
    let query = gateway.split_once('?').map(|(_, q)| q).unwrap_or_default();
    let base = resume_url.trim_end_matches('/');
    if query.is_empty() || resume_url.contains('?') { resume_url.into() } else { format!("{base}/?{query}") }
}

/// A part of `longest` that differs each time, so that many clients do not all try again at once.
fn jitter(longest: Duration) -> Duration {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    longest.mul_f64(f64::from(nanos % 1000) / 1000.0)
}

/// Sleeps for `wait`, a second at a time; false when the helper began stopping.
fn sleep_unless_stopping(helper: &Helper, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if helper.is_stopping() {
            return false;
        }
        std::thread::sleep((until - Instant::now()).min(Duration::from_millis(200)));
    }
    !helper.is_stopping()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resume_address_keeps_the_version_and_encoding() {
        let gateway = "wss://gateway.discord.gg/?v=9&encoding=json";
        assert_eq!(with_query("wss://gateway-us-east1-b.discord.gg", gateway), "wss://gateway-us-east1-b.discord.gg/?v=9&encoding=json");
        assert_eq!(with_query("ws://127.0.0.1:9/?v=9", gateway), "ws://127.0.0.1:9/?v=9");
    }
}
