//! A timer's runs: each fire of a timer (timers.rs), the conversation it started, the agent's last answer, and the
//! issues the agent recorded as findings with `harness timer finding`.

use super::*;

/// One issue a run recorded, and the queue item its Create ticket button made, if any.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimerFinding {
    pub id: i64,
    pub run: i64,
    pub text: String,
    pub created: String,
    pub ticket: Option<i64>,
}

/// One fire of a timer: when it started, the conversation it started, the agent's last answer once that conversation
/// ended (None before), and the issues it recorded, oldest first.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimerRun {
    pub id: i64,
    pub started: String,
    pub queue_item: Option<i64>,
    pub answer: Option<String>,
    pub findings: Vec<TimerFinding>,
    pub seen: bool,
}

/// The words that open a run's answer when it has an important error (src-tauri timers.rs asks the agent for them; the
/// timer pane shows a warning triangle on that run, timers.ts).
pub const ATTENTION: &str = "NEEDS ATTENTION";

/// SQL for the number of unread runs of the timer in `timer` (a column): not seen, and with something to see, which is
/// an answer that starts with ATTENTION past leading whitespace, or a finding. Matches `isUnread` in timers.ts.
pub(super) fn unread_sql(timer: &str) -> String {
    format!(
        "SELECT COUNT(*) FROM timer_runs r WHERE r.timer = {timer} AND NOT r.seen AND (
            ltrim(r.answer, ' ' || char(9, 10, 13)) GLOB '{ATTENTION}*'
            OR EXISTS (SELECT 1 FROM timer_findings f WHERE f.run = r.id))"
    )
}

/// Records that the user clicked run `run`, so it no longer counts as unread.
pub fn set_run_seen(conn: &Connection, run: i64) -> Result<(), String> {
    conn.execute("UPDATE timer_runs SET seen = 1 WHERE id = ?1", [run])
        .map(|_| ())
        .map_err(err)
}

/// Records that timer `timer` fired now: a run, and the timer's last fire. Returns the run's id.
pub fn record_timer_run(conn: &Connection, timer: i64) -> Result<i64, String> {
    conn.execute(
        &format!("UPDATE timers SET last_fired = {NOW} WHERE id = ?1"),
        [timer],
    )
    .map_err(err)?;
    conn.query_row(
        &format!("INSERT INTO timer_runs (timer, started) VALUES (?1, {NOW}) RETURNING id"),
        [timer],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Records that run `run` started conversation `item`.
pub fn set_run_item(conn: &Connection, run: i64, item: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE timer_runs SET queue_item = ?2 WHERE id = ?1",
        [run, item],
    )
    .map(|_| ())
    .map_err(err)
}

/// The run that started conversation `item`, if a timer started it.
pub fn run_for_item(conn: &Connection, item: i64) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT id FROM timer_runs WHERE queue_item = ?1 ORDER BY id DESC LIMIT 1",
        [item],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// Records finding `text` of run `run`; returns its id.
pub fn add_timer_finding(conn: &Connection, run: i64, text: &str) -> Result<i64, String> {
    conn.query_row(
        &format!(
            "INSERT INTO timer_findings (run, text, created) VALUES (?1, ?2, {NOW}) RETURNING id"
        ),
        params![run, text.trim()],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Saves `answer`, the last answer of run `run`'s agent.
pub fn set_run_answer(conn: &Connection, run: i64, answer: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE timer_runs SET answer = ?2 WHERE id = ?1",
        params![run, answer],
    )
    .map(|_| ())
    .map_err(err)
}

/// Finding `id`; an error when there is none.
pub fn timer_finding(conn: &Connection, id: i64) -> Result<TimerFinding, String> {
    conn.query_row(
        "SELECT id, run, text, created, ticket FROM timer_findings WHERE id = ?1",
        [id],
        to_finding,
    )
    .optional()
    .map_err(err)?
    .ok_or_else(|| format!("There is no finding {id}."))
}

/// Records that finding `id` became queue item `item`.
pub fn set_finding_ticket(conn: &Connection, id: i64, item: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE timer_findings SET ticket = ?2 WHERE id = ?1",
        [id, item],
    )
    .map(|_| ())
    .map_err(err)
}

fn to_finding(r: &Row) -> rusqlite::Result<TimerFinding> {
    Ok(TimerFinding {
        id: r.get(0)?,
        run: r.get(1)?,
        text: r.get(2)?,
        created: r.get(3)?,
        ticket: r.get(4)?,
    })
}

// shortcut: every run of the timer, however many; page them if an hourly timer's months of runs get slow to send.
/// Every run of timer `timer`, newest first, each with its findings.
pub fn timer_runs(conn: &Connection, timer: i64) -> Result<Vec<TimerRun>, String> {
    let mut stmt = conn.prepare("SELECT id, started, queue_item, answer, seen FROM timer_runs WHERE timer = ?1 ORDER BY id DESC").map_err(err)?;
    let rows = stmt.query_map([timer], |r| {
        Ok(TimerRun {
            id: r.get(0)?,
            started: r.get(1)?,
            queue_item: r.get(2)?,
            answer: r.get(3)?,
            findings: Vec::new(),
            seen: r.get(4)?,
        })
    });
    let mut runs: Vec<TimerRun> = rows.map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    let mut stmt = conn
        .prepare("SELECT f.id, f.run, f.text, f.created, f.ticket FROM timer_findings f JOIN timer_runs r ON r.id = f.run WHERE r.timer = ?1 ORDER BY f.id")
        .map_err(err)?;
    for finding in stmt.query_map([timer], to_finding).map_err(err)? {
        let finding = finding.map_err(err)?;
        if let Some(run) = runs.iter_mut().find(|r| r.id == finding.run) {
            run.findings.push(finding);
        }
    }
    Ok(runs)
}
