//! Timers that GitHub fires: a repository's workflow holds them, and each change to them goes there in a pull request
//! (src-tauri timers/publish.rs). These functions keep what each timer still waits for.

use super::*;

/// The secrets Harness itself saves in a repository, which no timer's commands may read.
pub const HARNESS_SECRETS: [&str; 2] = ["CLAUDE_CODE_OAUTH_TOKEN", "HARNESS_RUNNER_SECRET"];

/// Refuses a name that is not `owner/name`: it goes into the addresses GitHub is asked at.
pub(super) fn check_repository(repository: &str) -> Result<(), String> {
    let plain = |part: &str| !part.is_empty() && !part.starts_with('.') && part.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let named = repository.split_once('/').is_some_and(|(owner, name)| plain(owner) && plain(name));
    named.then_some(()).ok_or_else(|| format!("\"{repository}\" is not a GitHub repository: write owner/name."))
}

/// Refuses a name GitHub gives no secret, which would also break the workflow, and Harness's own secrets.
pub(super) fn check_secret_name(name: &str) -> Result<(), String> {
    let upper = name.to_ascii_uppercase();
    if HARNESS_SECRETS.contains(&upper.as_str()) {
        return Err(format!("{name} is Harness's own secret: a timer's commands may not read it."));
    }
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !name.starts_with(|c: char| c.is_ascii_digit());
    if name.is_empty() || !plain || upper.starts_with("GITHUB_") {
        return Err(format!("\"{name}\" cannot be the name of a repository secret."));
    }
    Ok(())
}

/// The repository whose workflow may still fire `timer` once it runs in `to` (None: on this Mac). While it leaves one
/// repository no other gets it, so there is at most one.
pub(super) fn left_repository(timer: &Timer, to: Option<&str>) -> Option<String> {
    timer.leaving_repository.clone().or_else(|| timer.repository.clone()).filter(|from| Some(from.as_str()) != to)
}

/// The timers in `repository`'s workflow or on their way in or out of it, oldest first.
pub fn timers_of_repository(conn: &Connection, repository: &str) -> Result<Vec<Timer>, String> {
    let of = |t: &Timer| [&t.repository, &t.leaving_repository].contains(&&Some(repository.to_string()));
    Ok(list_timers(conn, None)?.into_iter().filter(of).collect())
}

/// The repositories to look at: those with a timer that waits for a pull request to be opened or merged.
pub fn repositories_with_waiting_timers(conn: &Connection) -> Result<Vec<String>, String> {
    let waits = |t: &Timer| t.unpublished_changes > 0 || t.pull_request.is_some() || t.leaving_repository.is_some();
    let mut repositories: Vec<String> = list_timers(conn, None)?.into_iter().filter(waits).filter_map(|t| t.leaving_repository.or(t.repository)).collect();
    repositories.sort();
    repositories.dedup();
    Ok(repositories)
}

/// Records that the workflow of `timer`'s repository, or of the one it was leaving, is as it asks: a deleted timer goes,
/// one that left goes on to where it runs now, and any other waits for nothing. Nothing changes when `timer`, as read
/// before GitHub was asked, was changed since.
pub fn settle_timer(conn: &Connection, timer: &Timer) -> Result<(), String> {
    let changes: Option<i64> = conn.query_row("SELECT unpublished_changes FROM timers WHERE id = ?1", [timer.id], |r| r.get(0)).optional().map_err(err)?;
    if changes != Some(timer.unpublished_changes) {
        return Ok(());
    }
    if timer.removed {
        return super::timers::delete_timer(conn, timer.id);
    }
    // Back on this Mac, the times it had meanwhile do not fire it.
    let left = if timer.leaving_repository.is_some() { &format!(", last_fired = {NOW}, unpublished_changes = repository IS NOT NULL") } else { ", unpublished_changes = 0" };
    conn.execute(&format!("UPDATE timers SET leaving_repository = NULL, pull_request = NULL, publish_error = NULL{left} WHERE id = ?1"), [timer.id])
        .map(drop)
        .map_err(err)
}

/// Records that pull request `url` holds `timer`'s change, unless it was changed since it was read.
pub fn set_timer_pull_request(conn: &Connection, timer: &Timer, url: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE timers SET pull_request = ?3, publish_error = NULL, unpublished_changes = 0 WHERE id = ?1 AND unpublished_changes = ?2",
        params![timer.id, timer.unpublished_changes, url],
    )
    .map(drop)
    .map_err(err)
}

/// Records why the change of `timer` could not be put in a pull request.
pub fn set_timer_publish_error(conn: &Connection, timer: i64, error: &str) -> Result<(), String> {
    conn.execute("UPDATE timers SET publish_error = ?2 WHERE id = ?1", params![timer, error]).map(drop).map_err(err)
}

/// Records the time zone the workflow gives timer `timer`'s cron string.
pub fn set_timer_timezone(conn: &Connection, timer: i64, timezone: &str) -> Result<(), String> {
    conn.execute("UPDATE timers SET timezone = ?2 WHERE id = ?1", params![timer, timezone]).map(drop).map_err(err)
}
