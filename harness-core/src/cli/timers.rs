//! `harness timer add|remove|finding`: a project's timers (db/timers.rs), which start a conversation each time they
//! fire, and the findings those conversations report. Work on the database, without the app; the app's timer loop
//! (src-tauri timers.rs) fires them.

use rusqlite::Connection;

use super::{app_db, caller_pane, read_text};
use crate::{db, git};

/// `harness timer add "<cron>" <prompt file> [--github <owner/name>] [--secret <NAME>]...`: adds a timer to the caller's
/// project (`caller_project`) that starts a conversation with the file's text each time `<cron>` matches, or with
/// `--github` a run on GitHub that gets those of the repository's secrets; says its number and next fire.
pub fn timer_add(args: &[String]) -> Result<String, String> {
    let (cron, file, repository, secrets) = add_arguments(args).ok_or_else(|| crate::usage("timer add"))?;
    let prompt = read_text(file, "the timer's prompt")?;
    let conn = app_db()?;
    let cwd = std::env::current_dir().ok().and_then(|d| git::main_checkout(&d).or_else(|| Some(d.to_string_lossy().into_owned())));
    let project = caller_project(&conn, caller_pane().as_deref(), cwd.as_deref())?;
    let timer = db::add_timer(&conn, &project, db::TimerSettings { cron: cron.into(), prompt, repository, secrets })?;
    Ok(match timer.repository {
        Some(repository) => format!("Added timer {}. The Harness app opens a pull request for it in {repository} within a few minutes; it fires once that is merged.", timer.id),
        None => format!("Added timer {}; it fires next at {}.", timer.id, timer.next_fire.as_deref().unwrap_or("no time it can find")),
    })
}

/// The cron string, prompt file, repository and secret names in `args`; None when they are not `timer add`'s.
fn add_arguments(args: &[String]) -> Option<(&str, &str, Option<String>, Vec<String>)> {
    let [cron, file, options @ ..] = args else { return None };
    let (mut repository, mut secrets) = (None, vec![]);
    for option in options.chunks(2) {
        match option {
            [name, value] if name == "--github" && repository.is_none() => repository = Some(value.clone()),
            [name, value] if name == "--secret" => secrets.push(value.clone()),
            _ => return None,
        }
    }
    (repository.is_some() || secrets.is_empty()).then_some((cron, file, repository, secrets))
}

/// `harness timer remove <timer>`: removes the timer with its runs and findings; one on GitHub once the pull request
/// that takes it out of its workflow is merged.
pub fn timer_remove(args: &[String]) -> Result<String, String> {
    let [number] = args else { return Err(crate::usage("timer remove")) };
    let id: i64 = number.trim_start_matches('#').parse().map_err(|_| format!("{number} is not a timer number."))?;
    let conn = app_db()?;
    db::remove_timer(&conn, id)?;
    Ok(match db::timer(&conn, id).ok().and_then(|t| t.leaving_repository.or(t.repository)) {
        Some(repository) => format!("Timer {id} is removed once the pull request the Harness app opens in {repository} is merged. Until then GitHub still fires it."),
        None => format!("Removed timer {id}."),
    })
}

/// `harness timer finding <file>`, run by a conversation a timer started: records the file's text as one finding of
/// the run that started it (`caller_run`).
pub fn timer_finding(args: &[String]) -> Result<String, String> {
    let [file] = args else { return Err(crate::usage("timer finding")) };
    let text = read_text(file, "the finding")?;
    let conn = app_db()?;
    let run = caller_run(&conn, caller_pane().as_deref())?;
    let id = db::add_timer_finding(&conn, run, &text)?;
    Ok(format!("Recorded finding {id} of timer run {run}."))
}

/// The project a timer added from tmux pane `pane` and folder `folder` belongs to: that of the conversation or worker
/// in the pane, else the one project with `folder` as a project context.
fn caller_project(conn: &Connection, pane: Option<&str>, folder: Option<&str>) -> Result<String, String> {
    if let Some(item) = pane.map(|p| db::pane_item(conn, p)).transpose()?.flatten() {
        return Ok(db::queue_item(conn, item)?.project_id);
    }
    let projects = folder.map(|f| db::projects_with_context(conn, f)).transpose()?.unwrap_or_default();
    match &projects[..] {
        [project] => Ok(project.clone()),
        [] => Err("No project has this folder as a project context: run it in a project's folder or from a Harness conversation.".into()),
        _ => Err("More than one project has this folder as a project context: run it from a Harness conversation of the project.".into()),
    }
}

/// The timer run that started the conversation in tmux pane `pane`.
fn caller_run(conn: &Connection, pane: Option<&str>) -> Result<i64, String> {
    let pane = pane.ok_or("Not run by Harness: only a conversation a timer started can record a finding.")?;
    let item = db::pane_item(conn, pane)?.ok_or("This pane is not a Harness conversation: only a conversation a timer started can record a finding.")?;
    db::run_for_item(conn, item)?.ok_or_else(|| "No timer started this conversation, so it has no run to record a finding in.".into())
}

#[cfg(test)]
mod tests;
