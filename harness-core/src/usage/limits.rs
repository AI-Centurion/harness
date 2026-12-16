//! Each account's usage windows, and when an account is at its limit.

use super::*;

/// Writes `account`'s usage file whole, in the shape `windows` reads: each window `{"used_percentage", "resets_at"}`.
/// A name that cannot be an account is ignored.
pub fn record(dir: &Path, account: &str, five_hour: Option<Value>, seven_day: Option<Value>) {
    if is_account(account) {
        write(&file(dir, account, "json"), &json!({ "five_hour": five_hour, "seven_day": seven_day }).to_string());
    }
}

/// The five-hour and weekly windows of a `rate_limit_event` line, which a `claude -p` session writes after its
/// requests instead of running the status line, converted to `record`'s shape. None for any other line.
pub fn from_rate_limit_event(v: &Value) -> Option<(Option<Value>, Option<Value>)> {
    if v["type"] != "rate_limit_event" {
        return None;
    }
    let windows = v.get("rate_limit_info")?.get("unifiedWindows")?;
    let pick = |w: &str| {
        let w = windows.get(w)?;
        Some(json!({ "used_percentage": w.get("utilization")?.as_f64()? * 100.0, "resets_at": w.get("resetsAt")?.as_u64()? }))
    };
    Some((pick("five_hour"), pick("seven_day")))
}

/// The account's windows as last reported: (percent used, reset time, the window's name for the user).
pub fn windows(dir: &Path, account: &str) -> Vec<(f64, u64, &'static str)> {
    let usage: Value = std::fs::read(file(dir, account, "json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    [("five_hour", "five-hour"), ("seven_day", "weekly")]
        .iter()
        .filter_map(|&(w, name)| {
            let w = usage.get(w)?;
            Some((w.get("used_percentage")?.as_f64()?, w.get("resets_at")?.as_u64()?, name))
        })
        .collect()
}

/// The percent of a window at which Claude stops answering.
pub const HARD_LIMIT: f64 = 100.0;

/// When the account's usage comes back, if it is at `threshold` now: the reset of a window used to `threshold` percent
/// or more (`HARD_LIMIT` for the limit itself, an account's switch threshold for Automatic), or the time the hook wrote
/// at a refusal.
pub fn limited_until(dir: &Path, account: &str, now: u64, threshold: f64) -> Option<u64> {
    let full = windows(dir, account).into_iter().filter(|w| w.0 >= threshold && w.1 > now).map(|w| w.1).max();
    let hit = std::fs::read_to_string(file(dir, account, "hit")).ok().and_then(|t| t.trim().parse::<u64>().ok()).filter(|&t| t > now);
    full.max(hit)
}
