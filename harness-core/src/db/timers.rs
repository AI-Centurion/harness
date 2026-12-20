//! Project timers: each holds a cron string and a prompt, and starts a conversation with that prompt each time it
//! fires (src-tauri timers.rs). A fire is a run, and the agent records each issue it finds as a finding of its run.

use super::*;

/// One timer. `next_fire` is when it fires next from now; None while paused.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Timer {
    pub id: i64,
    pub project: String,
    pub cron: String,
    pub prompt: String,
    pub paused: bool,
    pub created: String,
    pub last_fired: Option<String>,
    pub next_fire: Option<String>,
}

/// One finding, with the run it came from: when the run started and the conversation it started.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimerFinding {
    pub id: i64,
    pub run: i64,
    pub text: String,
    pub created: String,
    pub run_started: String,
    pub queue_item: Option<i64>,
}

const TIMER_COLUMNS: &str = "id, project, cron, prompt, paused, created, last_fired";

fn to_timer(r: &Row) -> rusqlite::Result<Timer> {
    let (cron, paused): (String, bool) = (r.get(2)?, r.get(4)?);
    let next_fire = (!paused).then(|| crate::timers::next_after(&cron, chrono::Utc::now())).flatten().map(crate::timers::format_time);
    Ok(Timer { id: r.get(0)?, project: r.get(1)?, cron, prompt: r.get(3)?, paused, created: r.get(5)?, last_fired: r.get(6)?, next_fire })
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
pub fn add_timer(conn: &Connection, project: &str, cron: &str, prompt: &str) -> Result<Timer, String> {
    let (cron, prompt) = checked(cron, prompt)?;
    let id: i64 = conn
        .query_row(&format!("INSERT INTO timers (project, cron, prompt, created) VALUES (?1, ?2, ?3, {NOW}) RETURNING id"), params![project, cron, prompt], |r| r.get(0))
        .map_err(err)?;
    timer(conn, id)
}

/// Timer `id`; an error when there is none.
pub fn timer(conn: &Connection, id: i64) -> Result<Timer, String> {
    conn.query_row(&format!("SELECT {TIMER_COLUMNS} FROM timers WHERE id = ?1"), [id], to_timer).optional().map_err(err)?.ok_or_else(|| format!("There is no timer {id}."))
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
    let mut stmt = conn.prepare(&format!("SELECT {TIMER_COLUMNS} FROM timers WHERE ?1 IS NULL OR project = ?1 ORDER BY id")).map_err(err)?;
    let rows = stmt.query_map([project], to_timer).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Gives timer `id` a new cron string and prompt.
pub fn update_timer(conn: &Connection, id: i64, cron: &str, prompt: &str) -> Result<Timer, String> {
    let (cron, prompt) = checked(cron, prompt)?;
    conn.execute("UPDATE timers SET cron = ?2, prompt = ?3 WHERE id = ?1", params![id, cron, prompt]).map_err(err)?;
    timer(conn, id)
}

/// Pauses or resumes timer `id`. Resuming moves its last fire to now, so the times it missed while paused do not fire it.
pub fn set_timer_paused(conn: &Connection, id: i64, paused: bool) -> Result<Timer, String> {
    let resumed = if paused { "" } else { &format!(", last_fired = {NOW}") };
    conn.execute(&format!("UPDATE timers SET paused = ?2{resumed} WHERE id = ?1"), params![id, paused]).map_err(err)?;
    timer(conn, id)
}

/// Records that timer `timer` fired now: a run, and the timer's last fire. Returns the run's id.
pub fn record_timer_run(conn: &Connection, timer: i64) -> Result<i64, String> {
    conn.execute(&format!("UPDATE timers SET last_fired = {NOW} WHERE id = ?1"), [timer]).map_err(err)?;
    conn.query_row(&format!("INSERT INTO timer_runs (timer, started) VALUES (?1, {NOW}) RETURNING id"), [timer], |r| r.get(0)).map_err(err)
}

/// Records that run `run` started conversation `item`.
pub fn set_run_item(conn: &Connection, run: i64, item: i64) -> Result<(), String> {
    conn.execute("UPDATE timer_runs SET queue_item = ?2 WHERE id = ?1", [run, item]).map(|_| ()).map_err(err)
}

/// The run that started conversation `item`, if a timer started it.
pub fn run_for_item(conn: &Connection, item: i64) -> Result<Option<i64>, String> {
    conn.query_row("SELECT id FROM timer_runs WHERE queue_item = ?1 ORDER BY id DESC LIMIT 1", [item], |r| r.get(0)).optional().map_err(err)
}

/// Records finding `text` of run `run`; returns its id.
pub fn add_timer_finding(conn: &Connection, run: i64, text: &str) -> Result<i64, String> {
    conn.query_row(&format!("INSERT INTO timer_findings (run, text, created) VALUES (?1, ?2, {NOW}) RETURNING id"), params![run, text.trim()], |r| r.get(0)).map_err(err)
}

/// Each finding with its run, and its timer's project last.
const FINDING_QUERY: &str = "SELECT f.id, f.run, f.text, f.created, r.started, r.queue_item, t.project
    FROM timer_findings f JOIN timer_runs r ON r.id = f.run JOIN timers t ON t.id = r.timer";

fn to_finding(r: &Row) -> rusqlite::Result<TimerFinding> {
    Ok(TimerFinding { id: r.get(0)?, run: r.get(1)?, text: r.get(2)?, created: r.get(3)?, run_started: r.get(4)?, queue_item: r.get(5)? })
}

/// The findings of timer `timer`'s runs, newest first.
pub fn timer_findings(conn: &Connection, timer: i64) -> Result<Vec<TimerFinding>, String> {
    let mut stmt = conn.prepare(&format!("{FINDING_QUERY} WHERE r.timer = ?1 ORDER BY f.id DESC")).map_err(err)?;
    let rows = stmt.query_map([timer], to_finding).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Finding `id` and the project of its timer; an error when there is none.
pub fn timer_finding(conn: &Connection, id: i64) -> Result<(TimerFinding, String), String> {
    conn.query_row(&format!("{FINDING_QUERY} WHERE f.id = ?1"), [id], |r| Ok((to_finding(r)?, r.get(6)?)))
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("There is no finding {id}."))
}
