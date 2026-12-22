//! Each Claude account's newest usage reading and its last limit hit (usage.rs).

use super::*;

/// One usage window as Claude Code reported it: percent used and reset time (unix seconds), either missing when it
/// left that number out; both missing when it left the window out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    pub percent: Option<f64>,
    pub resets: Option<u64>,
}

/// Saves `account`'s five-hour and weekly windows as read at `read_at` (unix milliseconds), unless the stored reading
/// is as new or newer: readings arrive out of order, an agent's outbox read again after a restart for one.
pub fn save_reading(
    conn: &Connection,
    account: &str,
    five: Window,
    week: Window,
    read_at: i64,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO account_usage (account, five_pct, five_resets, week_pct, week_resets, read_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (account) DO UPDATE SET five_pct = excluded.five_pct, five_resets = excluded.five_resets,
            week_pct = excluded.week_pct, week_resets = excluded.week_resets, read_at = excluded.read_at
         WHERE excluded.read_at > account_usage.read_at",
        params![account, five.percent, five.resets.map(|t| t as i64), week.percent, week.resets.map(|t| t as i64), read_at],
    )
    .map_err(err)?;
    Ok(())
}

/// `account`'s newest reading: its five-hour and weekly windows. None before its first.
pub fn reading(conn: &Connection, account: &str) -> Result<Option<(Window, Window)>, String> {
    let window = |r: &Row, i: usize| -> rusqlite::Result<Window> {
        Ok(Window {
            percent: r.get(i)?,
            resets: r.get::<_, Option<i64>>(i + 1)?.map(|t| t as u64),
        })
    };
    conn.query_row(
        "SELECT five_pct, five_resets, week_pct, week_resets FROM account_usage WHERE account = ?1 AND read_at > 0",
        [account],
        |r| Ok((window(r, 0)?, window(r, 2)?)),
    )
    .optional()
    .map_err(err)
}

/// Saves that a request on `account` was refused, and that it is at its limit until `until` (unix seconds).
pub fn save_limit_hit(conn: &Connection, account: &str, until: u64) -> Result<(), String> {
    // A row made here has no reading yet: `read_at` 0 is older than any.
    conn.execute(
        "INSERT INTO account_usage (account, read_at, hit_until) VALUES (?1, 0, ?2)
         ON CONFLICT (account) DO UPDATE SET hit_until = excluded.hit_until",
        params![account, until as i64],
    )
    .map_err(err)?;
    Ok(())
}

/// Until when the last refusal on `account` holds it at its limit (unix seconds), whether past or not.
pub fn limit_hit(conn: &Connection, account: &str) -> Result<Option<u64>, String> {
    let until: Option<Option<i64>> = conn
        .query_row(
            "SELECT hit_until FROM account_usage WHERE account = ?1",
            [account],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    Ok(until.flatten().map(|t| t as u64))
}

/// RFC 3339 time `text` (as `written_at` gives it) in unix milliseconds, read by SQLite; None when it is no such time.
pub fn unix_millis(conn: &Connection, text: &str) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT CAST(unixepoch(?1, 'subsec') * 1000 AS INTEGER)",
        [text],
        |r| r.get(0),
    )
    .map_err(err)
}
