//! How long the helper waits, in one place, so that tests can run the same steps in milliseconds.

use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Timing {
    /// Before the second and third attempt of a request the relay failed (PROTOCOL.md 2.5).
    pub retry_waits: [Duration; 2],
    /// For the phone's reply to a request (8.3).
    pub phone_reply: Duration,
    /// Before pinging the phone about a request the user made that has no reply yet (8.3).
    pub slow_reply: Duration,
    /// For the phone's answer to the pairing opening (3.5).
    pub pairing_answer: Duration,
    /// Between rounds of acknowledgements (9.3).
    pub acknowledgements: Duration,
    /// Between regular pings of the phone (9.4); Harness's setting.
    pub ping_interval: Duration,
    /// After a missed ping, doubled after each further miss up to 64 times (9.4).
    pub missed_ping_retry: Duration,
    /// For the phone's reply to a regular ping, and to one a slow request triggered (9.4).
    pub ping_reply: Duration,
    pub slow_ping_reply: Duration,
    /// After the live connection opens: before sending acknowledgements, and after (9.5).
    pub take_over_waits: [Duration; 2],
    /// The first wait before reconnecting, and the step of the later ones (9.6).
    pub reconnect_first: Duration,
    pub reconnect_step: Duration,
    /// A connection down longer than this takes over again when it is back (9.4, 9.6).
    pub down_long: Duration,
    /// For the phone to confirm a sent message before `send` is answered (HARNESS-EXCHANGE.md 3).
    pub send_confirmation: Duration,
    /// Before sending again when the phone failed a send for a moment (13.1).
    pub send_retries: [Duration; 3],
    /// Between pages of older conversations (10.1).
    pub conversation_pages: Duration,
}

impl Timing {
    /// The waits PROTOCOL.md gives.
    pub fn google() -> Timing {
        let seconds = Duration::from_secs;
        Timing {
            retry_waits: [seconds(1), seconds(2)],
            phone_reply: seconds(60),
            slow_reply: seconds(5),
            pairing_answer: seconds(20),
            acknowledgements: seconds(5),
            ping_interval: seconds(20 * 60),
            missed_ping_retry: seconds(60),
            ping_reply: seconds(60),
            slow_ping_reply: seconds(10),
            take_over_waits: [seconds(2), seconds(1)],
            reconnect_first: seconds(2),
            reconnect_step: seconds(5),
            down_long: seconds(60),
            send_confirmation: seconds(30),
            send_retries: [seconds(3), seconds(8), seconds(20)],
            conversation_pages: seconds(30),
        }
    }
}
