//! How long the gateway waits between tries, and waiting so that stopping the helper cuts it short.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::helper::Helper;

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

/// A part of `longest` that differs each time, so that many clients do not all try again at once.
pub(super) fn jitter(longest: Duration) -> Duration {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    longest.mul_f64(f64::from(nanos % 1000) / 1000.0)
}

/// Sleeps for `wait`, looking every 200 milliseconds whether the helper began stopping; false when it did.
pub(super) fn sleep_unless_stopping(helper: &Helper, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if helper.is_stopping() {
            return false;
        }
        std::thread::sleep((until - Instant::now()).min(Duration::from_millis(200)));
    }
    !helper.is_stopping()
}
