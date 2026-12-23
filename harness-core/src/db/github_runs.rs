//! The commands agents started on GitHub (run_on_github.rs). The runs started by one call are one request, reported to
//! the agent together once all have a result.

use rusqlite::Row;

use super::*;

/// What one `harness-command run-on-github` call runs on: the calling item, and the commit it pushed.
pub struct GithubRequest {
    pub item_id: i64,
    /// `owner/name`.
    pub repository: String,
    pub branch: String,
    pub commit: String,
}

/// A command GitHub started, and its run there.
#[derive(Debug, Clone, PartialEq)]
pub struct StartedGithubRun {
    pub run_id: i64,
    pub command: String,
    pub url: String,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq)]
pub struct GithubRunResult {
    /// GitHub's word for it, such as `success`, `failure` or `cancelled`.
    pub conclusion: String,
    pub finished_at: Option<String>,
    /// The error lines of a run that did not succeed.
    pub errors: Option<String>,
    /// What a run that succeeded left for its agent, such as a coverage table, or that a skipped one is to run here.
    pub message: Option<String>,
}

/// A saved run.
#[derive(Debug, Clone, PartialEq)]
pub struct GithubRun {
    pub started: StartedGithubRun,
    pub request_id: i64,
    pub item_id: i64,
    pub repository: String,
    pub branch: String,
    pub commit: String,
    pub started_at: String,
    /// Whether it started over a day ago: GitHub ends every run of these workflows well before.
    pub overdue: bool,
    pub result: Option<GithubRunResult>,
    /// The time from its start to its end, waiting for a runner included.
    pub seconds: Option<f64>,
}

/// Saves `runs`, just started for `request`.
pub fn add_github_runs(conn: &Connection, request: &GithubRequest, runs: &[StartedGithubRun]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    for run in runs {
        tx.execute(
            &format!(
                "INSERT INTO github_runs (run_id, request_id, item_id, repository, branch, commit_hash, command, url, started_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, {NOW})"
            ),
            params![run.run_id, runs[0].run_id, request.item_id, request.repository, request.branch, request.commit, run.command, run.url],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)
}

/// Every run without a result.
pub fn unfinished_github_runs(conn: &Connection) -> Result<Vec<GithubRun>, String> {
    github_runs(conn, "conclusion IS NULL")
}

/// Every run not reported to its agent whose whole request has results, in the order they started.
pub fn github_runs_to_report(conn: &Connection) -> Result<Vec<GithubRun>, String> {
    github_runs(conn, "reported_at IS NULL AND request_id NOT IN (SELECT request_id FROM github_runs WHERE conclusion IS NULL)")
}

/// Item `item_id`'s runs that go on or ended in the last 10 minutes, in the order they started.
pub fn recent_github_runs(conn: &Connection, item_id: i64) -> Result<Vec<GithubRun>, String> {
    github_runs(conn, &format!("item_id = {item_id} AND (conclusion IS NULL OR (julianday('now') - julianday(finished_at)) * 1440 < 10)"))
}

/// Item `item_id`'s run `run_id`; an error when that run is not the item's.
pub fn item_github_run(conn: &Connection, item_id: i64, run_id: i64) -> Result<GithubRun, String> {
    let run = github_runs(conn, &format!("item_id = {item_id} AND run_id = {run_id}"))?.pop();
    run.ok_or_else(|| "This item has no such run on GitHub.".to_string())
}

/// The runs for which `condition` holds.
fn github_runs(conn: &Connection, condition: &str) -> Result<Vec<GithubRun>, String> {
    let sql = format!(
        "SELECT run_id, command, url, request_id, item_id, repository, branch, commit_hash, julianday('now') - julianday(started_at) > 1,
             conclusion, finished_at, errors, message, (julianday(finished_at) - julianday(started_at)) * 86400, started_at
         FROM github_runs WHERE {condition} ORDER BY request_id, run_id"
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let runs = stmt.query_map([], github_run).map_err(err)?.collect::<Result<_, _>>().map_err(err);
    runs
}

fn github_run(r: &Row) -> rusqlite::Result<GithubRun> {
    let (finished_at, errors, message) = (r.get(10)?, r.get(11)?, r.get(12)?);
    Ok(GithubRun {
        started: StartedGithubRun { run_id: r.get(0)?, command: r.get(1)?, url: r.get(2)? },
        request_id: r.get(3)?,
        item_id: r.get(4)?,
        repository: r.get(5)?,
        branch: r.get(6)?,
        commit: r.get(7)?,
        overdue: r.get(8)?,
        result: r.get::<_, Option<String>>(9)?.map(|conclusion| GithubRunResult { conclusion, finished_at, errors, message }),
        seconds: r.get(13)?,
        started_at: r.get(14)?,
    })
}

/// Saves how run `run_id` ended.
pub fn finish_github_run(conn: &Connection, run_id: i64, result: &GithubRunResult) -> Result<(), String> {
    let sql = "UPDATE github_runs SET conclusion = ?2, finished_at = ?3, errors = ?4, message = ?5 WHERE run_id = ?1";
    conn.execute(sql, params![run_id, result.conclusion, result.finished_at, result.errors, result.message]).map(drop).map_err(err)
}

/// Records that the results of request `request_id` were left for its agent.
pub fn set_github_request_reported(conn: &Connection, request_id: i64) -> Result<(), String> {
    conn.execute(&format!("UPDATE github_runs SET reported_at = {NOW} WHERE request_id = ?1"), [request_id]).map(drop).map_err(err)
}

/// Whether item `item_id` has a run whose result it was not sent yet.
pub fn awaits_github(conn: &Connection, item_id: i64) -> Result<bool, String> {
    let sql = "SELECT EXISTS (SELECT 1 FROM github_runs WHERE item_id = ?1 AND reported_at IS NULL)";
    conn.query_row(sql, [item_id], |r| r.get(0)).map_err(err)
}

/// Whether item `item_id` started `command` on `commit` before and was not sent its result yet.
pub fn awaits_github_command(conn: &Connection, item_id: i64, command: &str, commit: &str) -> Result<bool, String> {
    let sql = "SELECT EXISTS (SELECT 1 FROM github_runs WHERE item_id = ?1 AND command = ?2 AND commit_hash = ?3 AND reported_at IS NULL)";
    conn.query_row(sql, params![item_id, command, commit], |r| r.get(0)).map_err(err)
}
