//! Holding a Production project's pull request back from merging while it changes the interface and its description shows
//! no picture of it (`git::pr_lacks_screenshots`), and telling its worker to add one.

use super::*;

/// What the worker of a pull request held for its screenshots is told, once per hold.
pub(super) const SCREENSHOTS_MISSING: &str = prompts::text(include_str!("../../../prompts/messages/screenshots-missing.md"));

/// Clears `lacksScreenshots` on each pull request in the list `prs` whose project is not in Production: the one whose
/// agent opened it (`agentProject`, from `mark_agent_projects`), else `project`, the one whose folder the list is of.
pub(crate) fn hold_only_in_production(prs: &mut Value, projects: &[db::Project], project: &str) {
    for pr in prs.as_array_mut().into_iter().flatten().filter(|pr| pr["lacksScreenshots"] == true) {
        let owner = pr["agentProject"].as_str().unwrap_or(project);
        if !in_production(projects, owner) {
            pr["lacksScreenshots"] = false.into();
        }
    }
}

fn in_production(projects: &[db::Project], id: &str) -> bool {
    projects.iter().any(|p| p.id == id && p.production)
}

/// Whether `item`'s open pull request `pr`, read in `folder`, is held back for its screenshots.
pub(super) fn lacks_screenshots(projects: &[db::Project], item: &QueueItem, folder: &str, pr: &Value) -> bool {
    pr["state"] == "OPEN" && in_production(projects, &item.project_id) && crate::git::pr_lacks_screenshots(Path::new(folder), pr)
}

/// What to do about GitHub's auto-merge, which would merge a held pull request without asking Harness.
#[derive(Debug, PartialEq)]
pub(super) enum AutoMergeStep {
    TurnOff,
    TurnOnAgain,
}

/// The step for pull request `pr`, given whether it `lacks_screenshots`, `requested`, its item's `merge_requested`, and
/// whether its worker `stopped` its automerge (`automerge_stop_reason`), after which it is never turned on again.
pub(super) fn auto_merge_step(pr: &Value, lacks_screenshots: bool, requested: Option<&str>, stopped: bool) -> Option<AutoMergeStep> {
    if lacks_screenshots {
        return (!pr["autoMergeRequest"].is_null()).then_some(AutoMergeStep::TurnOff);
    }
    (!stopped && pr["state"] == "OPEN" && pr["isDraft"] != true && requested == Some(GITHUB_AUTO_MERGE_HELD)).then_some(AutoMergeStep::TurnOnAgain)
}

/// Turns GitHub's auto-merge off on `item`'s pull request `pr` (`number`, in `folder`) while it `lacks_screenshots`, and on
/// again after. GitHub refusing is logged; the next poll tries again.
pub(super) fn hold_auto_merge(app: &AppHandle, item: &QueueItem, folder: &str, number: i64, pr: &Value, lacks_screenshots: bool) -> Result<(), String> {
    let stopped = item.automerge_stop_reason.is_some();
    let Some(step) = auto_merge_step(pr, lacks_screenshots, item.merge_requested.as_deref(), stopped) else { return Ok(()) };
    let (cwd, n) = (Path::new(folder), number as u32);
    let (done, requested) = match step {
        AutoMergeStep::TurnOff => (crate::git::disable_auto_merge(cwd, n), GITHUB_AUTO_MERGE_HELD),
        AutoMergeStep::TurnOnAgain => (crate::git::enable_auto_merge(cwd, n, pr["headRefOid"].as_str().unwrap_or_default()), GITHUB_AUTO_MERGE),
    };
    if let Err(e) = done {
        eprintln!("queue: pull request #{number}: could not change its auto-merge ({step:?}): {e}");
        return Ok(());
    }
    with_db(&app.state::<Db>(), |c| db::set_merge_requested(c, folder, number, requested))
}

/// The event to add when whether a pull request `lacks_screenshots` differs from what the `last` such event said:
/// `screenshots_missing`, on which its worker is told, or `screenshots_added`.
pub(super) fn screenshots_event(lacks_screenshots: bool, last: Option<&str>) -> Option<&'static str> {
    (lacks_screenshots != (last == Some("screenshots_missing"))).then_some(if lacks_screenshots { "screenshots_missing" } else { "screenshots_added" })
}

/// Tells the worker of `item`, once per hold, that its pull request `pr` (`number`) `lacks_screenshots`: the one whose pane
/// is in `live`, else a new one (`tell_or_requeue`). Gives back whether the item stays as it is, because the worker was
/// just told or is still at it; once its turn has ended the item goes to review, held, for the user to see.
/// A draft waits until it is marked ready, and a conflict or checks item leaves it to the pull request's own item.
pub(super) fn worker_adds_screenshots(app: &AppHandle, projects: &[db::Project], item: &QueueItem, number: i64, pr: &Value, lacks_screenshots: bool, live: &HashSet<String>) -> Result<bool, String> {
    if pr["isDraft"] == true || archives_when_ready(item) {
        return Ok(false);
    }
    let db = app.state::<Db>();
    let last = with_db(&db, |c| db::last_event(c, item.id, &["screenshots_missing", "screenshots_added"]))?;
    let Some(event) = screenshots_event(lacks_screenshots, last.as_deref()) else {
        let agent = with_db(&db, |c| Ok(agent_of(c, item.clone())))?;
        return Ok(lacks_screenshots && worker_is_busy(app, projects, &agent, live)?);
    };
    if lacks_screenshots {
        let message = prompts::fill(SCREENSHOTS_MISSING, &[("number", &number.to_string())]);
        if tell_or_requeue(app, item, live, &message, item.checks_head.as_deref().unwrap_or_default())? == Told::Nobody {
            return Ok(false);
        }
    }
    with_db(&db, |c| db::add_event(c, item.id, event, None))?;
    Ok(lacks_screenshots)
}

/// Whether the worker `agent` runs in a pane in `live` and is still at work: mid-turn, or waiting for a command of its
/// own, here or on GitHub.
fn worker_is_busy(app: &AppHandle, projects: &[db::Project], agent: &QueueItem, live: &HashSet<String>) -> Result<bool, String> {
    let (Some(pane), Some(session)) = (agent.worker_pane.as_deref().filter(|p| live.contains(*p)), agent.worker_session_id.as_deref()) else { return Ok(false) };
    let Some(project) = projects.iter().find(|p| p.id == agent.project_id) else { return Ok(false) };
    let records = sessions::session_dir(&home(app)?.join(".claude"), &main_folder(app, project)?, session);
    let turn = read_turn_state(app, agent, pane, &records, session)?;
    let awaits_github = with_db(&app.state::<Db>(), |c| db::awaits_github(c, agent.id))?;
    Ok(!turn.asking && (!turn.ended || turn.background_command || awaits_github))
}
