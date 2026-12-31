//! The cron strings and the time zone of timers GitHub fires. GitHub reads a cron string in the zone given beside it, so
//! a timer keeps its local time when the clocks change.

use std::path::Path;

use chrono::{DateTime, Local, SecondsFormat, TimeDelta, Utc};
use croner::Cron;

/// The shortest time GitHub leaves between two scheduled runs.
const SHORTEST: TimeDelta = TimeDelta::minutes(5);
/// Enough times to pass every gap between them, however many minutes of an hour match.
const TIMES_LOOKED_AT: usize = 61;

/// `cron` as GitHub takes it, with one space between its fields; an error when GitHub would refuse it or never run it
/// that often.
pub fn github_cron(cron: &str) -> Result<String, String> {
    let fields: Vec<&str> = cron.split_whitespace().collect();
    let parsed = super::parse(cron)?;
    let known = |field: &&str| field.chars().all(|c| c.is_ascii_digit() || "*,-/".contains(c)) || is_name_list(field);
    if fields.len() != 5 || !fields.iter().all(known) || fields[4].contains('7') {
        return Err(format!("GitHub does not take \"{}\": use five fields with only numbers, names such as MON, and * , - and /, and 0 for Sunday.", cron.trim()));
    }
    if shortest_gap(&parsed, Utc::now()).is_some_and(|gap| gap < SHORTEST) {
        return Err("GitHub runs a timer at most once every 5 minutes. Choose a longer interval, or run it on this Mac.".into());
    }
    Ok(fields.join(" "))
}

/// Whether `field` holds month or day names, alone or in ranges and lists, such as `MON-FRI`.
fn is_name_list(field: &str) -> bool {
    const NAMES: [&str; 19] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC", "SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
    field.split([',', '-']).all(|name| NAMES.contains(&name.to_ascii_uppercase().as_str()))
}

fn shortest_gap(cron: &Cron, after: DateTime<Utc>) -> Option<TimeDelta> {
    let times: Vec<_> = cron.iter_after(after.with_timezone(&Local)).take(TIMES_LOOKED_AT).collect();
    times.windows(2).map(|pair| pair[1].with_timezone(&Utc) - pair[0].with_timezone(&Utc)).min()
}

/// The time `days` days ago as GitHub writes times, so the two compare as text.
pub fn github_time_days_ago(days: i64) -> String {
    (Utc::now() - TimeDelta::days(days)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// This Mac's time zone, as `Europe/Amsterdam`: the end of the path /etc/localtime links to.
pub fn local_timezone() -> Option<String> {
    timezone_of(&std::fs::read_link("/etc/localtime").ok()?)
}

fn timezone_of(link: &Path) -> Option<String> {
    link.to_str()?.split_once("zoneinfo/").map(|(_, zone)| zone.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cron_string_github_takes_is_kept_with_single_spaces() {
        assert_eq!(github_cron(" 0  9 * * MON-FRI ").unwrap(), "0 9 * * MON-FRI");
        assert_eq!(github_cron("*/5 * * * *").unwrap(), "*/5 * * * *");
        assert_eq!(github_cron("30 5,17 1-15 */2 *").unwrap(), "30 5,17 1-15 */2 *");
    }

    #[test]
    fn what_github_would_refuse_is_refused() {
        for cron in ["0 0 L * *", "0 0 * * 1#2", "0 0 0 * * *", "0 0 * * 7"] {
            assert!(github_cron(cron).unwrap_err().contains("GitHub does not take"), "{cron}");
        }
        assert!(github_cron("hourly").unwrap_err().contains("is not a cron string"));
    }

    #[test]
    fn times_less_than_five_minutes_apart_are_refused_also_across_the_hour() {
        for cron in ["* * * * *", "*/4 * * * *", "0,58 * * * *", "10,13 3 * * *"] {
            assert!(github_cron(cron).unwrap_err().contains("at most once every 5 minutes"), "{cron}");
        }
    }

    #[test]
    fn a_time_days_ago_is_written_as_github_writes_times() {
        let written = github_time_days_ago(7);
        assert!(written.ends_with('Z') && written.len() == "2026-12-31T19:00:00Z".len(), "{written}");
        let age = Utc::now() - DateTime::parse_from_rfc3339(&written).unwrap().with_timezone(&Utc);
        assert_eq!(age.num_days(), 7);
    }

    #[test]
    fn the_time_zone_is_the_end_of_the_link() {
        assert_eq!(timezone_of(Path::new("/var/db/timezone/zoneinfo/America/Argentina/Salta")).as_deref(), Some("America/Argentina/Salta"));
        assert_eq!(timezone_of(Path::new("/etc/other")), None);
    }
}
