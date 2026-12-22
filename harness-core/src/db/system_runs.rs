//! One-shot helper runs in the System project: each triager, judge, context mapper and Slack triager run, with the
//! Claude Code session whose transcript it left, so the user can read the transcript after the run ends.

use super::*;

/// One helper run. `role` is the persona role that ran (`triager`, `judge`, `context-mapper`, `slack-triager`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SystemRun {
    pub id: i64,
    pub role: String,
    pub title: String,
    pub session_id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub error: Option<String>,
}

/// How many runs `list_system_runs` returns, newest first.
const LISTED: i64 = 100;

/// Records that `role` started a run titled `title` in Claude Code session `session_id`; returns the run's id.
pub fn start_system_run(
    conn: &Connection,
    role: &str,
    title: &str,
    session_id: &str,
) -> Result<i64, String> {
    conn.query_row(
        &format!("INSERT INTO system_runs (role, title, session_id, started_at) VALUES (?1, ?2, ?3, {NOW}) RETURNING id"),
        params![role, title, session_id],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Records that run `id` ended, with the error it failed with if it did.
pub fn end_system_run(conn: &Connection, id: i64, error: Option<&str>) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE system_runs SET ended_at = {NOW}, error = ?2 WHERE id = ?1"),
        params![id, error],
    )
    .map(|_| ())
    .map_err(err)
}

/// The error of a run that was still going when Harness quit.
pub const QUIT_DURING_RUN: &str = "Harness quit during the run.";

/// At app start: ends every run left without an end, as no run outlives the app.
pub fn end_unfinished_system_runs(conn: &Connection) -> Result<(), String> {
    conn.execute(
        &format!("UPDATE system_runs SET ended_at = {NOW}, error = ?1 WHERE ended_at IS NULL"),
        [QUIT_DURING_RUN],
    )
    .map(|_| ())
    .map_err(err)
}

/// The latest runs, newest first.
pub fn list_system_runs(conn: &Connection) -> Result<Vec<SystemRun>, String> {
    let mut stmt = conn
        .prepare("SELECT id, role, title, session_id, started_at, ended_at, error FROM system_runs ORDER BY id DESC LIMIT ?1")
        .map_err(err)?;
    let rows = stmt
        .query_map([LISTED], |r| {
            Ok(SystemRun {
                id: r.get(0)?,
                role: r.get(1)?,
                title: r.get(2)?,
                session_id: r.get(3)?,
                started_at: r.get(4)?,
                ended_at: r.get(5)?,
                error: r.get(6)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
