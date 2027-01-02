//! Times: the one inside a Discord ID, the ISO 8601 times Discord writes, and now.

use std::time::{SystemTime, UNIX_EPOCH};

/// 2015-01-01 in milliseconds since 1970: where the times in Discord's IDs start.
const DISCORD_EPOCH: u64 = 1_420_070_400_000;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// When the thing with Discord ID `id` was made, in seconds since 1970.
pub fn id_seconds(id: &str) -> Option<i64> {
    let id: u64 = id.parse().ok()?;
    Some(((id >> 22) + DISCORD_EPOCH) as i64 / 1000)
}

/// An ID of the form Discord gives things made now, as its web app makes a new message's nonce.
pub fn id_now() -> String {
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    (millis.saturating_sub(DISCORD_EPOCH) << 22).to_string()
}

/// Seconds since 1970 of a time such as `2027-01-02T03:04:05.678000+00:00`; None for any other text.
pub fn iso_seconds(text: &str) -> Option<i64> {
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if text.get(4..5) != Some("-") || text.get(10..11) != Some("T") || !(1..=12).contains(&month) {
        return None;
    }
    let offset = match text.rfind(['+', '-']).filter(|&at| at > 18) {
        Some(at) => {
            let sign = if &text[at..=at] == "-" { -1 } else { 1 };
            let hours = text.get(at + 1..at + 3)?.parse::<i64>().ok()?;
            let minutes = text.get(at + 4..at + 6)?.parse::<i64>().ok()?;
            sign * (hours * 3600 + minutes * 60)
        }
        None => 0,
    };
    Some(days_since_1970(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset)
}

/// Howard Hinnant's days_from_civil.
fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_time_in_an_id_and_in_discords_iso_times() {
        // Discord's documented example: 175928847299117063 was made at 2016-04-30 11:18:25.796 UTC.
        assert_eq!(id_seconds("175928847299117063"), Some(1_462_015_105));
        assert_eq!(iso_seconds("2016-04-30T11:18:25.796000+00:00"), Some(1_462_015_105));
        assert_eq!(iso_seconds("2016-04-30T13:18:25+02:00"), Some(1_462_015_105));
        assert_eq!(iso_seconds("2016-04-30T11:18:25Z"), Some(1_462_015_105));
        assert_eq!(iso_seconds("not a time"), None);
        assert!(id_seconds(&id_now()).is_some_and(|made| (made - now()).abs() <= 1));
    }
}
