//! The schedules of project timers (db/timers.rs): checking a cron string, and whether a timer is due.

use std::str::FromStr;

use chrono::{DateTime, Local, Utc};
use croner::Cron;

/// Parses `cron`, a 5-field cron string (minute, hour, day of month, month, day of week) read in local time; an error
/// that says why it is not one.
pub fn parse(cron: &str) -> Result<Cron, String> {
    Cron::from_str(cron.trim()).map_err(|e| format!("\"{}\" is not a cron string: {e}", cron.trim()))
}

/// The first time `cron` matches after `after`; None when it is no cron string or never matches again.
pub fn next_after(cron: &str, after: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let next = parse(cron).ok()?.find_next_occurrence(&after.with_timezone(&Local), false).ok()?;
    Some(next.with_timezone(&Utc))
}

/// Whether a timer on schedule `cron` that last fired (or was made) at `since` is due at `now`: its first time after
/// `since` has come. However many of its times passed meanwhile, as while the Mac slept, it is due once, as firing
/// moves `since` to the time it fired.
pub fn due(cron: &str, since: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    next_after(cron, since).is_some_and(|next| next <= now)
}

/// A time the database wrote (db.rs `NOW`); None for anything else.
pub fn parse_time(time: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(time).ok().map(|t| t.with_timezone(&Utc))
}

/// `time` as the database writes times, e.g. 2026-12-05T14:03:00.000Z.
pub fn format_time(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time: &str) -> DateTime<Utc> {
        parse_time(time).unwrap()
    }

    #[test]
    fn a_five_field_cron_string_parses_and_anything_else_says_why_not() {
        assert!(parse("* * * * *").is_ok());
        assert!(parse(" 0 * * * * ").is_ok());
        assert!(parse("every hour").unwrap_err().starts_with("\"every hour\" is not a cron string"));
        assert!(parse("").is_err());
    }

    #[test]
    fn the_next_time_is_the_first_match_after_the_given_one() {
        assert_eq!(next_after("*/15 * * * *", at("2026-05-01T10:07:30.000Z")), Some(at("2026-05-01T10:15:00.000Z")));
        assert_eq!(next_after("*/15 * * * *", at("2026-05-01T10:15:00.000Z")), Some(at("2026-05-01T10:30:00.000Z")));
        assert_eq!(next_after("bogus", at("2026-05-01T10:15:00.000Z")), None);
    }

    #[test]
    fn a_timer_is_due_once_its_next_time_has_come_however_many_it_missed() {
        let fired = at("2026-05-01T10:15:00.000Z");
        assert!(!due("*/15 * * * *", fired, at("2026-05-01T10:29:59.000Z")));
        assert!(due("*/15 * * * *", fired, at("2026-05-01T10:30:00.000Z")));
        // Asleep all night: due, and firing then moves `since` past every missed time.
        let woke = at("2026-05-02T07:00:20.000Z");
        assert!(due("*/15 * * * *", fired, woke));
        assert!(!due("*/15 * * * *", woke, at("2026-05-02T07:01:00.000Z")));
    }

    #[test]
    fn a_time_written_is_read_back() {
        let t = at("2026-05-01T10:15:00.250Z");
        assert_eq!(format_time(t), "2026-05-01T10:15:00.250Z");
        assert_eq!(parse_time("yesterday"), None);
    }
}
