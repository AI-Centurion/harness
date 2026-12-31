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
    /// The repository, as `owner/name`, whose GitHub Actions fire it (github_timers.rs); None for this Mac.
    pub repository: Option<String>,
    /// The names of that repository's secrets its runs get.
    pub secrets: Vec<String>,
    /// The time zone GitHub reads its cron string in, as `Europe/Amsterdam`; None on this Mac and until it is published.
    pub timezone: Option<String>,
    /// The repository whose workflow still fires it, after it moved elsewhere or was deleted.
    pub leaving_repository: Option<String>,
    /// Deleted, and kept until no workflow fires it.
    pub removed: bool,
    /// How many changes were made to it since the last pull request.
    pub unpublished_changes: i64,
    /// The address of the pull request that holds its last change and waits for its merge.
    pub pull_request: Option<String>,
    /// Why its change could not be put in a pull request.
    pub publish_error: Option<String>,
}

impl Timer {
    /// Whether this Mac fires it: not while a repository's workflow still does.
    pub fn runs_on_mac(&self) -> bool {
        self.repository.is_none() && self.leaving_repository.is_none() && !self.removed
    }
}

/// What the user chooses for a timer.
#[derive(Debug, Clone, Default)]
pub struct TimerSettings {
    pub cron: String,
    pub prompt: String,
    pub repository: Option<String>,
    pub secrets: Vec<String>,
}

impl TimerSettings {
    /// The settings of a timer this Mac fires.
    pub fn on_mac(cron: &str, prompt: &str) -> Self {
        TimerSettings { cron: cron.into(), prompt: prompt.into(), ..Default::default() }
    }

    /// The settings a timer may be saved with, trimmed; an error when the cron string does not parse, the prompt is
    /// empty, or GitHub could not run it.
    fn checked(self) -> Result<Self, String> {
        crate::timers::parse(&self.cron)?;
        let prompt = self.prompt.trim().to_string();
        if prompt.is_empty() {
            return Err("The timer's prompt is empty.".into());
        }
        let Some(repository) = self.repository else {
            return Ok(TimerSettings { cron: self.cron.trim().into(), prompt, repository: None, secrets: vec![] });
        };
        let cron = crate::timers::github_cron(&self.cron)?;
        check_repository(&repository)?;
        self.secrets.iter().try_for_each(|name| check_secret_name(name))?;
        Ok(TimerSettings { cron, prompt, repository: Some(repository), secrets: self.secrets })
    }
}

/// The columns `to_timer` reads.
fn timer_columns() -> String {
    format!(
        "id, project, cron, prompt, paused, created, last_fired, ({}) AS unread, repository, secrets, timezone,
         leaving_repository, removed, unpublished_changes, pull_request, publish_error",
        super::timer_runs::unread_sql("timers.id")
    )
}

fn to_timer(r: &Row) -> rusqlite::Result<Timer> {
    let on_mac = Timer {
        id: r.get("id")?,
        project: r.get("project")?,
        cron: r.get("cron")?,
        prompt: r.get("prompt")?,
        paused: r.get("paused")?,
        created: r.get("created")?,
        last_fired: r.get("last_fired")?,
        unread: r.get("unread")?,
        ..Default::default()
    };
    add_github_columns(on_mac, r).map(|timer| Timer { next_fire: next_fire(&timer), ..timer })
}

/// `timer` with where row `r` says it runs on GitHub, and what it waits for there.
fn add_github_columns(timer: Timer, r: &Row) -> rusqlite::Result<Timer> {
    Ok(Timer {
        repository: r.get("repository")?,
        secrets: serde_json::from_str(&r.get::<_, String>("secrets")?).unwrap_or_default(),
        timezone: r.get("timezone")?,
        leaving_repository: r.get("leaving_repository")?,
        removed: r.get("removed")?,
        unpublished_changes: r.get("unpublished_changes")?,
        pull_request: r.get("pull_request")?,
        publish_error: r.get("publish_error")?,
        ..timer
    })
}

/// When `timer` fires next; None while it is paused or deleted, and when GitHub reads its times in another time zone than
/// this Mac's, in which this Mac cannot work them out.
fn next_fire(timer: &Timer) -> Option<String> {
    let elsewhere = timer.timezone.is_some() && timer.timezone != crate::timers::local_timezone();
    if timer.paused || timer.removed || elsewhere {
        return None;
    }
    crate::timers::next_after(&timer.cron, chrono::Utc::now()).map(crate::timers::format_time)
}

/// Adds a timer to `project` with `settings`.
pub fn add_timer(conn: &Connection, project: &str, settings: TimerSettings) -> Result<Timer, String> {
    let s = settings.checked()?;
    let id: i64 = conn
        .query_row(
            &format!(
                "INSERT INTO timers (project, cron, prompt, repository, secrets, unpublished_changes, created)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?4 IS NOT NULL, {NOW}) RETURNING id"
            ),
            params![project, s.cron, s.prompt, s.repository, json(&s.secrets)?],
            |r| r.get(0),
        )
        .map_err(err)?;
    timer(conn, id)
}

fn json(names: &[String]) -> Result<String, String> {
    serde_json::to_string(names).map_err(|e| e.to_string())
}

/// Timer `id`; an error when there is none.
pub fn timer(conn: &Connection, id: i64) -> Result<Timer, String> {
    conn.query_row(&format!("SELECT {} FROM timers WHERE id = ?1", timer_columns()), [id], to_timer).optional().map_err(err)?.ok_or_else(|| format!("There is no timer {id}."))
}

/// Removes timer `id` with its runs and their findings; an error when there is none. One a repository's workflow may
/// still fire is only marked as removed, until its pull request merged (github_timers.rs `settle_timer`).
pub fn remove_timer(conn: &Connection, id: i64) -> Result<(), String> {
    let timer = timer(conn, id)?;
    if timer.repository.is_none() && timer.leaving_repository.is_none() {
        return delete_timer(conn, id);
    }
    conn.execute("UPDATE timers SET removed = 1, unpublished_changes = unpublished_changes + 1 WHERE id = ?1", [id]).map(drop).map_err(err)
}

/// Deletes timer `id` with its runs and their findings.
pub(super) fn delete_timer(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute_batch(&format!(
        "DELETE FROM timer_findings WHERE run IN (SELECT id FROM timer_runs WHERE timer = {id});
         DELETE FROM timer_runs WHERE timer = {id};
         DELETE FROM timers WHERE id = {id};"
    ))
    .map_err(err)
}

/// The timers of `project`, or of every project for None, oldest first.
pub fn list_timers(conn: &Connection, project: Option<&str>) -> Result<Vec<Timer>, String> {
    let mut stmt = conn.prepare(&format!("SELECT {} FROM timers WHERE ?1 IS NULL OR project = ?1 ORDER BY id", timer_columns())).map_err(err)?;
    let rows = stmt.query_map([project], to_timer).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Gives timer `id` new settings.
pub fn update_timer(conn: &Connection, id: i64, settings: TimerSettings) -> Result<Timer, String> {
    let s = settings.checked()?;
    let leaving = left_repository(&timer(conn, id)?, s.repository.as_deref());
    conn.execute(
        "UPDATE timers SET cron = ?2, prompt = ?3, repository = ?4, secrets = ?5, leaving_repository = ?6,
            timezone = CASE WHEN ?4 IS NULL THEN NULL ELSE timezone END,
            unpublished_changes = CASE WHEN ?4 IS NULL AND ?6 IS NULL THEN 0 ELSE unpublished_changes + 1 END
         WHERE id = ?1",
        params![id, s.cron, s.prompt, s.repository, json(&s.secrets)?, leaving],
    )
    .map_err(err)?;
    timer(conn, id)
}

/// Pauses or resumes timer `id`. Resuming moves its last fire to now, so the times it missed while paused do not fire it.
pub fn set_timer_paused(conn: &Connection, id: i64, paused: bool) -> Result<Timer, String> {
    let resumed = if paused { "" } else { &format!(", last_fired = {NOW}") };
    let sql = format!("UPDATE timers SET paused = ?2, unpublished_changes = unpublished_changes + (repository IS NOT NULL){resumed} WHERE id = ?1");
    conn.execute(&sql, params![id, paused]).map_err(err)?;
    timer(conn, id)
}
