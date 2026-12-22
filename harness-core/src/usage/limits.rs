//! Each account's usage windows, and when an account is at its limit.

use super::*;

pub use crate::db::Window;

/// Saves `account`'s windows as read at `read_at` (unix milliseconds), unless a newer reading is stored already. A name
/// that cannot be an account is ignored.
pub fn record(
    conn: &Connection,
    account: &str,
    five: Window,
    week: Window,
    read_at: i64,
) -> Result<(), String> {
    if !is_account(account) {
        return Ok(());
    }
    crate::db::save_reading(conn, account, five, week, read_at)
}

/// A window as the status line and the old usage files give it: `{"used_percentage", "resets_at"}`, null when missing.
pub(super) fn window_of(w: Option<&Value>) -> Window {
    let w = w.unwrap_or(&Value::Null);
    Window {
        percent: w["used_percentage"].as_f64(),
        resets: w["resets_at"].as_u64(),
    }
}

/// The windows of a `rate_limit_event` line, which a `claude -p` session writes after its requests instead of running
/// the status line, and when it was written.
#[derive(Debug, PartialEq)]
pub struct RateLimitEvent {
    pub five: Window,
    pub week: Window,
    /// RFC 3339; missing from Claude Code before 2.1.333.
    pub written_at: Option<String>,
}

/// The `rate_limit_event` of outbox line `v`; None for any other line.
pub fn from_rate_limit_event(v: &Value) -> Option<RateLimitEvent> {
    if v["type"] != "rate_limit_event" {
        return None;
    }
    let windows = v.get("rate_limit_info")?.get("unifiedWindows")?;
    let pick = |w: &str| {
        let w = &windows[w];
        Window {
            percent: w["utilization"].as_f64().map(|u| u * 100.0),
            resets: w["resetsAt"].as_u64(),
        }
    };
    Some(RateLimitEvent {
        five: pick("five_hour"),
        week: pick("seven_day"),
        written_at: v["written_at"].as_str().map(String::from),
    })
}

/// The account's windows in its newest reading: (percent used, reset time, the window's name for the user).
pub fn windows(conn: &Connection, account: &str) -> Result<Vec<(f64, u64, &'static str)>, String> {
    let Some((five, week)) = crate::db::reading(conn, account)? else {
        return Ok(vec![]);
    };
    Ok([(five, "five-hour"), (week, "weekly")]
        .into_iter()
        .filter_map(|(w, name)| Some((w.percent?, w.resets?, name)))
        .collect())
}

/// The percent of a window at which Claude stops answering.
pub const HARD_LIMIT: f64 = 100.0;

/// When the account's usage comes back, if it is at `threshold` now: the reset of a window used to `threshold` percent
/// or more (`HARD_LIMIT` for the limit itself, an account's switch threshold for Automatic), or the time the limit-hit
/// hook saved at a refusal.
pub fn limited_until(
    conn: &Connection,
    account: &str,
    now: u64,
    threshold: f64,
) -> Result<Option<u64>, String> {
    let full = windows(conn, account)?
        .into_iter()
        .filter(|w| w.0 >= threshold && w.1 > now)
        .map(|w| w.1)
        .max();
    let hit = crate::db::limit_hit(conn, account)?.filter(|&t| t > now);
    Ok(full.max(hit))
}
