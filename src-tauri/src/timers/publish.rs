//! Brings GitHub up to date with the timers it fires (db/github_timers.rs): each change goes into one pull request per
//! repository, and the timer waits until that is merged. A change made offline, or with `harness-command`, is picked up
//! by the loop.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use harness_core::{git, timers::local_timezone};
use tauri::{AppHandle, Manager};

use crate::db::{self, Timer};
use crate::github_actions::{self as github, DefaultBranch};
use crate::{home, with_db, Db};

const LOOK_EVERY: Duration = Duration::from_secs(120);

/// One at a time, so two changes do not write the branch at once.
static PUBLISHING: Mutex<()> = Mutex::new(());

/// Looks every two minutes at each repository a timer waits for. Nothing is asked of GitHub when none does.
pub fn start_publishing(app: AppHandle) {
    std::thread::spawn(move || loop {
        publish_waiting(&app);
        std::thread::sleep(LOOK_EVERY);
    });
}

/// Publishes every waiting change, keeping what went wrong with the timers it holds up.
pub(crate) fn publish_waiting(app: &AppHandle) {
    let _publishing = PUBLISHING.lock().unwrap_or_else(|e| e.into_inner());
    let db = app.state::<Db>();
    // Again once a timer left one repository, for the one it goes to.
    for _ in 0..2 {
        for repository in with_db(&db, db::repositories_with_waiting_timers).unwrap_or_default() {
            if let Err(e) = publish(app, &repository) {
                eprintln!("timers: {repository}: {e}");
                let _ = with_db(&db, |c| {
                    let waiting = db::timers_of_repository(c, &repository)?.into_iter().filter(|t| t.unpublished_changes > 0);
                    waiting.into_iter().try_for_each(|t| db::set_timer_publish_error(c, t.id, &e))
                });
            }
        }
    }
}

/// Settles the timers whose change is on `repository`'s default branch, and puts the changes no pull request holds in one.
fn publish(app: &AppHandle, repository: &str) -> Result<(), String> {
    let (db, home) = (app.state::<Db>(), home(app)?);
    let changed = with_db(&db, |c| db::timers_of_repository(c, repository))?.iter().any(|t| t.unpublished_changes > 0);
    if changed {
        let timezone = local_timezone().ok_or("This Mac's time zone could not be read.")?;
        // One zone for all: GitHub tells a run only the cron string that fired it, not the zone.
        with_db(&db, |c| db::timers_of_repository(c, repository)?.iter().filter(|t| t.repository.as_deref() == Some(repository)).try_for_each(|t| db::set_timer_timezone(c, t.id, &timezone)))?;
    }
    let base = github::default_branch(&home, repository)?;
    let timers = with_db(&db, |c| db::timers_of_repository(c, repository))?;
    let (settled, waiting): (Vec<Timer>, Vec<Timer>) = timers.iter().cloned().partition(|t| github::is_as_asked(t, repository, &base.files));
    with_db(&db, |c| settled.iter().filter(|t| waits(t)).try_for_each(|t| db::settle_timer(c, t)))?;
    if changed {
        propose(app, repository, &base, &timers, &waiting)?;
    }
    Ok(())
}

fn waits(timer: &Timer) -> bool {
    timer.unpublished_changes > 0 || timer.pull_request.is_some() || timer.leaving_repository.is_some() || timer.removed
}

/// Puts what `timers` ask of `repository` in its pull request, which `waiting` then wait for; closes it when they ask
/// for nothing the default branch does not have.
fn propose(app: &AppHandle, repository: &str, base: &DefaultBranch, timers: &[Timer], waiting: &[Timer]) -> Result<(), String> {
    let (db, home) = (app.state::<Db>(), home(app)?);
    let files = github::timer_files(timers, repository);
    if waiting.is_empty() {
        return github::withdraw_timer_files(&home, repository);
    }
    if files.workflow.is_some() {
        save_claude_token(&db, repository, waiting)?;
    }
    let url = github::propose_timer_files(&home, repository, base, &files)?;
    with_db(&db, |c| waiting.iter().try_for_each(|t| db::set_timer_pull_request(c, t, &url)))
}

/// Saves the Claude token scheduled runs sign in with, unless the repository has one of its own: no app is there to
/// save one as they start. A later task in the repository may save another account's.
fn save_claude_token(db: &Db, repository: &str, timers: &[Timer]) -> Result<(), String> {
    let Some(timer) = timers.iter().find(|t| t.repository.as_deref() == Some(repository)) else { return Ok(()) };
    let folder = with_db(db, |c| project_repositories(c, &timer.project))?
        .into_iter()
        .find(|(name, _)| name == repository)
        .map(|(_, folder)| folder)
        .ok_or_else(|| format!("{repository} is not a repository of the timer's project."))?;
    let token = github::run_token(db, &timer.project, &folder)?;
    github::save_run_token(db, &folder, &token)
}

/// The GitHub repositories among `project`'s contexts, as `owner/name`, each with its folder.
pub(crate) fn project_repositories(c: &rusqlite::Connection, project: &str) -> Result<Vec<(String, PathBuf)>, String> {
    let project = db::list_projects(c, true)?.into_iter().find(|p| p.id == project).ok_or("There is no such project.")?;
    let folders = project.project_contexts.into_iter().map(|f| PathBuf::from(f.path));
    let mut repositories: Vec<(String, PathBuf)> = folders.filter_map(|f| Some((git::origin_owner_name(&f)?, f))).collect();
    repositories.sort();
    repositories.dedup_by(|a, b| a.0 == b.0);
    Ok(repositories)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_waits_while_github_does_not_yet_do_what_it_asks() {
        assert!(!waits(&Timer { repository: Some("o/r".into()), ..Default::default() }));
        for waiting in [
            Timer { unpublished_changes: 1, ..Default::default() },
            Timer { pull_request: Some("u".into()), ..Default::default() },
            Timer { leaving_repository: Some("o/r".into()), ..Default::default() },
            Timer { removed: true, ..Default::default() },
        ] {
            assert!(waits(&waiting), "{waiting:?}");
        }
    }

    #[test]
    fn a_projects_repositories_are_its_folders_on_github_each_once() {
        let root = std::env::temp_dir().join(format!("harness-timer-repositories-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let conn = db::open(":memory:").unwrap();
        let project = db::create_project(&conn, "p").unwrap().id;
        for (name, origin) in [("b", Some("https://github.com/o/site.git")), ("a", Some("git@github.com:o/r.git")), ("copy", Some("https://github.com/o/r.git")), ("local", None)] {
            let folder = root.join(name);
            std::fs::create_dir_all(&folder).unwrap();
            git::run("git", &folder, &["init", "-q"]).unwrap();
            origin.map(|url| git::run("git", &folder, &["remote", "add", "origin", url]).unwrap());
            db::add_project_context(&conn, &project, folder.to_str().unwrap()).unwrap();
        }
        assert_eq!(project_repositories(&conn, &project).unwrap(), [("o/r".into(), root.join("a")), ("o/site".into(), root.join("b"))]);
        db::archive_project(&conn, &project).unwrap();
        assert_eq!(project_repositories(&conn, &project).unwrap().len(), 2, "its timers may still wait for GitHub");
        assert_eq!(project_repositories(&conn, "none").unwrap_err(), "There is no such project.");
    }
}
