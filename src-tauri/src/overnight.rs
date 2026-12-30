//! Improvement work for idle projects at night: once a day, in the hour from 4 am, when "Improve idle projects
//! overnight" is on in Settings, each eligible project (`Night::eligible`) gets a deklonk item, and a Production project also
//! a security review on Fable. Their pull requests wait for the user (`db::add_harness_item`).

use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::{accounts, db, prompts, queue, usage, with_db, Db};

/// The setting keys of the switch, of the weekly usage in percent from which a project's account is too busy, and of
/// the local date (YYYY-MM-DD) of the last run.
pub const ENABLED: &str = "overnight_enabled";
pub const THRESHOLD: &str = "overnight_threshold";
const LAST_RUN: &str = "overnight_last_run";
const DEFAULT_THRESHOLD: u8 = 70;
/// The local hour in which the run happens; a Mac asleep or a Harness closed through that hour skips the night.
/// It is the hour in which overnight items stop starting (queue/to_start.rs `NIGHT_END`), as the items added are not
/// overnight ones and would hold those back.
const RUN_HOUR: i32 = 4;
/// The local hour of the nightly backup (backup/job.rs) and of measuring the build folders (command_costs.rs).
pub(crate) const MAINTENANCE_HOUR: i32 = 3;
/// How long a repository's pull request list may be cached (the sidebar's sweep refreshes it).
const PR_LIST_AGE: Duration = Duration::from_secs(300);
const MODEL_SECURITY: &str = "fable";

const DEKLONK: &str = prompts::text(include_str!("../../prompts/overnight/deklonk.md"));
const SECURITY: &str = prompts::text(include_str!("../../prompts/overnight/security.md"));

/// Whether the switch is on; off unless saved as "true".
pub fn enabled(c: &Connection) -> Result<bool, String> {
    Ok(db::get_setting(c, ENABLED)?.as_deref() == Some("true"))
}

/// The saved threshold in percent; `DEFAULT_THRESHOLD` when never saved or saved as anything but 0 to 100.
pub fn threshold(c: &Connection) -> Result<u8, String> {
    Ok(db::get_setting(c, THRESHOLD)?.and_then(|v| v.parse().ok()).filter(|t| *t <= 100).unwrap_or(DEFAULT_THRESHOLD))
}

/// Refuses a threshold above 100 percent.
pub fn refuse_bad_threshold(threshold: u8) -> Result<(), String> {
    if threshold > 100 {
        return Err("The overnight usage threshold must be 0 to 100%.".into());
    }
    Ok(())
}

/// Looks every minute for the night's run (`claim_night`), then runs it (`run`).
pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = tick(&app) {
            eprintln!("overnight: {e}");
        }
        std::thread::sleep(Duration::from_secs(60));
    });
}

fn tick(app: &AppHandle) -> Result<(), String> {
    let Some((today, hour)) = local_now() else { return Ok(()) };
    let db = app.state::<Db>();
    if !with_db(&db, |c| claim_night(c, &today, hour))? {
        return Ok(());
    }
    if !run(&db, &open_prs_in).is_empty() {
        queue::nudge();
    }
    Ok(())
}

/// Today's local date as YYYY-MM-DD and the local hour; None when the clock cannot be read.
pub(crate) fn local_now() -> Option<(String, i32)> {
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return None;
    }
    Some((format!("{:04}-{:02}-{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday), tm.tm_hour))
}

/// Whether tonight's run is due at local `hour` on `today`: the switch is on, it is the run hour, and the last run was
/// not today. When due, records today as the last run, so the run happens once a day.
fn claim_night(c: &Connection, today: &str, hour: i32) -> Result<bool, String> {
    Ok(enabled(c)? && claim_day(c, LAST_RUN, today, hour, RUN_HOUR)?)
}

/// Whether a once-a-day job whose last day is saved under setting `last` is due at local `hour` on `today`: it is
/// `run_hour` and the job has not run today. When due, records today under `last`, so the job runs once a day.
pub(crate) fn claim_day(c: &Connection, last: &str, today: &str, hour: i32, run_hour: i32) -> Result<bool, String> {
    if hour != run_hour || db::get_setting(c, last)?.as_deref() == Some(today) {
        return Ok(false);
    }
    db::set_setting(c, last, today)?;
    Ok(true)
}

/// Lists the open pull requests of the repository in a folder: `open_prs_in`, or a stand-in in tests.
type OpenPrs<'a> = &'a dyn Fn(&Path) -> Result<Vec<Value>, String>;

/// Goes through the projects in the left-hand list's order and adds each eligible one's items. A project that fails a
/// check or whose items cannot be added is skipped, and the others still go ahead. Returns the items added.
fn run(db: &Db, open_prs: OpenPrs) -> Vec<i64> {
    let (projects, threshold) = match with_db(db, |c| Ok((db::visible_projects(c, false)?, threshold(c)?))) {
        Ok(read) => read,
        Err(e) => {
            eprintln!("overnight: {e}");
            return vec![];
        }
    };
    let night = Night { db, threshold, open_prs };
    let mut added = vec![];
    for project in &projects {
        match night.improve(project) {
            Ok(ids) => added.extend(ids),
            Err(e) => eprintln!("overnight: {}: {e}", project.name),
        }
    }
    added
}

/// What a night's run reads each project's eligibility from: the database, which holds the usage figures too, the
/// weekly usage threshold in percent, and the pull request lists.
struct Night<'a> {
    db: &'a Db,
    threshold: u8,
    open_prs: OpenPrs<'a>,
}

impl Night<'_> {
    /// Adds `project`'s items when it is `eligible`; returns them, none when it is not.
    fn improve(&self, project: &db::Project) -> Result<Vec<i64>, String> {
        if !self.eligible(project)? {
            return Ok(vec![]);
        }
        with_db(self.db, |c| add_items(c, project))
    }

    /// Whether `project` gets tonight's items: it is above the agent line, its queue is empty in every section (In
    /// progress and Review too), its account has room, and it has no open pull request. The pull requests come last,
    /// as they may ask GitHub.
    fn eligible(&self, project: &db::Project) -> Result<bool, String> {
        Ok(above_agent_line(project) && self.queue_is_empty(project)? && !self.account_is_busy(project)? && !self.has_open_prs(project)?)
    }

    /// Whether `project` has no live item, waiting or not: `db::Project::queue` counts only the waiting ones.
    fn queue_is_empty(&self, project: &db::Project) -> Result<bool, String> {
        with_db(self.db, |c| db::queue_items(c, &project.id)).map(|items| items.is_empty())
    }

    /// Whether the account `project`'s items would run on (its own, or Automatic's pick) has used `threshold`
    /// percent of its weekly limit or more; not when it has reported no figure.
    fn account_is_busy(&self, project: &db::Project) -> Result<bool, String> {
        let used = with_db(self.db, |c| weekly_used(c, &accounts::pick(c, project.choice())?))?;
        Ok(used.is_some_and(|used| used >= f64::from(self.threshold)))
    }

    /// Whether any of `project`'s repositories has an open pull request the sidebar lists.
    fn has_open_prs(&self, project: &db::Project) -> Result<bool, String> {
        for folder in &project.project_contexts {
            let dependabot = project.dependabot_overrides.get(&folder.path).copied().unwrap_or(project.dependabot_prs);
            let mut prs = Value::Array((self.open_prs)(Path::new(&folder.path))?);
            queue::mark_agent_projects_in(self.db, &folder.path, &mut prs)?;
            if prs.as_array().into_iter().flatten().any(|pr| listed(pr, &project.id, dependabot)) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Whether `project` is above the line in the project list below which projects get no agents.
/// shortcut: that line does not exist yet, so every project is above it; read the line once it does.
fn above_agent_line(_project: &db::Project) -> bool {
    true
}

/// `account`'s percent used of its weekly window, while that window has not reset; None when it reported none.
fn weekly_used(c: &Connection, account: &str) -> Result<Option<f64>, String> {
    let now = usage::now();
    Ok(usage::windows(c, account)?.into_iter().find(|w| w.2 == "weekly" && w.1 > now).map(|w| w.0))
}

/// Whether project `project`'s sidebar lists open pull request `pr`: one that concerns the user there, such as one this
/// project's agent opened under any account (queue.rs `involved_in`), or Dependabot's when the repository shows those
/// (`dependabot`).
fn listed(pr: &Value, project: &str, dependabot: bool) -> bool {
    queue::involved_in(pr, project) || (dependabot && pr["dependabot"] == true)
}

/// The open pull requests of the repository in `folder`, from the list the sidebar shows, before its filter.
fn open_prs_in(folder: &Path) -> Result<Vec<Value>, String> {
    let prs = crate::git::pull_requests_within(folder, PR_LIST_AGE)?;
    Ok(prs.as_array().cloned().unwrap_or_default())
}

/// Adds the deklonk item to `project`, and in Production the security review on Fable. Returns their numbers.
fn add_items(c: &Connection, project: &db::Project) -> Result<Vec<i64>, String> {
    let mut ids = vec![db::add_harness_item(c, &project.id, DEKLONK, None)?];
    if project.production {
        ids.push(db::add_harness_item(c, &project.id, SECURITY, Some(MODEL_SECURITY))?);
    }
    Ok(ids)
}

#[cfg(test)]
mod tests;
