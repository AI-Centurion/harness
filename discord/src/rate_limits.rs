//! Discord's rate limits: how long to wait before the next request on a route, from the headers of the last answer,
//! and how long a 429 says to wait before trying again.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

/// A wait longer than this is not waited out: the request fails, and the user can try again.
pub const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// When each route may be asked again. A route is a request's method and path, without its query.
#[derive(Default)]
pub struct RateLimits(Mutex<HashMap<String, Instant>>);

impl RateLimits {
    /// How long to wait before asking `route` at `now`.
    pub fn wait_before(&self, route: &str, now: Instant) -> Duration {
        let next = self.0.lock().unwrap_or_else(|p| p.into_inner()).get(route).copied();
        next.map_or(Duration::ZERO, |next| next.saturating_duration_since(now))
    }

    /// Notes what an answer's headers say of `route`: when none of its requests is left, it waits until the reset.
    pub fn note(&self, route: &str, header: impl Fn(&str) -> Option<String>, now: Instant) {
        let remaining = header("x-ratelimit-remaining");
        let reset_after = header("x-ratelimit-reset-after").and_then(|s| s.parse::<f64>().ok());
        let mut next = self.0.lock().unwrap_or_else(|p| p.into_inner());
        match (remaining.as_deref(), reset_after) {
            (Some("0"), Some(after)) => {
                next.insert(route.to_string(), now + seconds(after));
            }
            _ => {
                next.remove(route);
            }
        }
    }
}

/// How long a 429 answer says to wait: its body's `retry_after`, else its Retry-After header, in seconds.
pub fn retry_after(body: &Value, header: Option<&str>) -> Duration {
    let after = body["retry_after"].as_f64().or_else(|| header.and_then(|h| h.parse().ok())).unwrap_or(1.0);
    seconds(after)
}

fn seconds(s: f64) -> Duration {
    Duration::from_secs_f64(s.clamp(0.0, 3600.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_route_with_no_requests_left_waits_until_its_reset() {
        let limits = RateLimits::default();
        let now = Instant::now();
        let headers = |name: &str| match name {
            "x-ratelimit-remaining" => Some("0".to_string()),
            "x-ratelimit-reset-after" => Some("2.5".to_string()),
            _ => None,
        };
        limits.note("POST /channels/1/messages", headers, now);
        assert_eq!(limits.wait_before("POST /channels/1/messages", now), Duration::from_millis(2500));
        assert_eq!(limits.wait_before("GET /users/@me", now), Duration::ZERO);
        limits.note("POST /channels/1/messages", |_| None, now);
        assert_eq!(limits.wait_before("POST /channels/1/messages", now), Duration::ZERO);
    }

    #[test]
    fn a_429_is_waited_out_as_its_body_says_else_as_its_header_says() {
        assert_eq!(retry_after(&json!({ "retry_after": 0.25 }), Some("9")), Duration::from_millis(250));
        assert_eq!(retry_after(&json!({}), Some("3")), Duration::from_secs(3));
        assert_eq!(retry_after(&json!({}), None), Duration::from_secs(1));
    }
}
