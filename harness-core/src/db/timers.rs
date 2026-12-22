//! Project timers: each holds a cron string and a prompt, and starts a conversation with that prompt each time it
//! fires (src-tauri timers.rs). Each fire is a run (timer_runs.rs).

use super::*;

/// One timer. `next_fire` is when it fires next from now; None while paused.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Timer {
    pub id: i64,
    pub project: String,
    pub cron: String,
    pub prompt: String,
    pub paused: bool,
    pub created: String,
    pub last_fired: Option<String>,
    pub next_fire: Option<String>,
    /// How many of its runs are unread (timer_runs.rs `unread_sql`).
    pub unread: i64,
}

/// The columns `to_timer` reads, last the count of unread runs.
fn timer_columns() -> String {
    format!(
        "id, project, cron, prompt, paused, created, last_fired, ({})",
        super::timer_runs::unread_sql("timers.id")
    )
}

fn to_timer(r: &Row) -> rusqlite::Result<Timer> {
    let (cron, paused): (String, bool) = (r.get(2)?, r.get(4)?);
    let next_fire = (!paused)
        .then(|| crate::timers::next_after(&cron, chrono::Utc::now()))
        .flatten()
        .map(crate::timers::format_time);
    Ok(Timer {
        id: r.get(0)?,
        project: r.get(1)?,
        cron,
        prompt: r.get(3)?,
        paused,
        created: r.get(5)?,
        last_fired: r.get(6)?,
        next_fire,
        unread: r.get(7)?,
    })
}

/// The cron string and prompt a timer may be saved with, trimmed; an error when the cron string does not parse or the
/// prompt is empty.
fn checked<'a>(cron: &'a str, prompt: &'a str) -> Result<(&'a str, &'a str), String> {
    crate::timers::parse(cron)?;
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Err("The timer's prompt is empty.".into());
    }
    Ok((cron.trim(), prompt))
}

/// Adds a timer to `project` that fires on `cron` with `prompt`.
pub fn add_timer(
    conn: &Connection,
    project: &str,
    cron: &str,
    prompt: &str,
) -> Result<Timer, String> {
    let (cron, prompt) = checked(cron, prompt)?;
    let id: i64 = conn
        .query_row(&format!("INSERT INTO timers (project, cron, prompt, created) VALUES (?1, ?2, ?3, {NOW}) RETURNING id"), params![project, cron, prompt], |r| r.get(0))
        .map_err(err)?;
    timer(conn, id)
}

/// Timer `id`; an error when there is none.
pub fn timer(conn: &Connection, id: i64) -> Result<Timer, String> {
    conn.query_row(
        &format!("SELECT {} FROM timers WHERE id = ?1", timer_columns()),
        [id],
        to_timer,
    )
    .optional()
    .map_err(err)?
    .ok_or_else(|| format!("There is no timer {id}."))
}

/// Removes timer `id` with its runs and their findings; an error when there is none.
pub fn remove_timer(conn: &Connection, id: i64) -> Result<(), String> {
    timer(conn, id)?;
    conn.execute_batch(&format!(
        "DELETE FROM timer_findings WHERE run IN (SELECT id FROM timer_runs WHERE timer = {id});
         DELETE FROM timer_runs WHERE timer = {id};
         DELETE FROM timers WHERE id = {id};"
    ))
    .map_err(err)
}

/// The timers of `project`, or of every project for None, oldest first.
pub fn list_timers(conn: &Connection, project: Option<&str>) -> Result<Vec<Timer>, String> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {} FROM timers WHERE ?1 IS NULL OR project = ?1 ORDER BY id",
            timer_columns()
        ))
        .map_err(err)?;
    let rows = stmt.query_map([project], to_timer).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Gives timer `id` a new cron string and prompt.
pub fn update_timer(conn: &Connection, id: i64, cron: &str, prompt: &str) -> Result<Timer, String> {
    let (cron, prompt) = checked(cron, prompt)?;
    conn.execute(
        "UPDATE timers SET cron = ?2, prompt = ?3 WHERE id = ?1",
        params![id, cron, prompt],
    )
    .map_err(err)?;
    timer(conn, id)
}

/// Pauses or resumes timer `id`. Resuming moves its last fire to now, so the times it missed while paused do not fire it.
pub fn set_timer_paused(conn: &Connection, id: i64, paused: bool) -> Result<Timer, String> {
    let resumed = if paused {
        ""
    } else {
        &format!(", last_fired = {NOW}")
    };
    conn.execute(
        &format!("UPDATE timers SET paused = ?2{resumed} WHERE id = ?1"),
        params![id, paused],
    )
    .map_err(err)?;
    timer(conn, id)
}
