//! Listing a project's queue, and every project's.

use super::*;

/// The project's queue, each triaging item with its triager's newest step.
pub fn list(app: &AppHandle, project: &str) -> Result<Vec<QueueItem>, String> {
    let db = app.state::<Db>();
    let mut items = with_db(&db, |c| db::queue_items(c, project))?;
    fill_overlaps(app, &mut items);
    mark_force_starting(&mut items);
    mark_agent_on_github(&mut items);
    if items.iter().any(|i| i.state == "triaging") {
        let project = with_db(&db, |c| db::list_projects(c, true))?.into_iter().find(|p| p.id == project);
        let dir = match project {
            Some(p) => sessions::records_dir(&home(app)?.join(".claude"), &triage_folder(app, &p, false)?),
            None => return Ok(items),
        };
        for item in items.iter_mut().filter(|i| i.state == "triaging") {
            if let Some(s) = &item.triager_session_id {
                item.step = sessions::last_tool(&dir.join(format!("{s}.jsonl")), STEP_CHARS);
            }
        }
    }
    Ok(items)
}

/// Sets `agent_on_github` on each working, checking or conversing item whose agent runs on GitHub, so the card shows
/// GitHub's logo instead of the robot, and, while its run goes on, `agent_github_ends_at` to when GitHub ends the job.
fn mark_agent_on_github(items: &mut [QueueItem]) {
    for item in items.iter_mut().filter(|i| matches!(i.state.as_str(), "working" | "checks" | "talking")) {
        let run = item.worker_pane.as_deref().and_then(crate::agent::remote_run);
        item.agent_on_github = run.is_some();
        item.agent_github_ends_at = run.filter(|r| !r.ended).map(|r| r.asked_at + GITHUB_JOB_TIMEOUT);
    }
}

/// Every project's queue items, each running worker's and conversation's `step` set to what its newest tool call does
/// (`sessions::last_intent`), which the page shows under its name and its pull request's row as what it is doing now.
pub fn list_all(app: &AppHandle) -> Result<Vec<QueueItem>, String> {
    let db = app.state::<Db>();
    let mut items = with_db(&db, db::all_queue_items)?;
    fill_overlaps(app, &mut items);
    mark_force_starting(&mut items);
    mark_agent_on_github(&mut items);
    let quality: Vec<(i64, i64)> = items.iter().filter(|i| is_code_quality(i.kind.as_deref())).filter_map(|i| Some((i.parent_id?, i.id))).collect();
    for item in &mut items {
        item.deklonk = quality.iter().find(|(parent, _)| *parent == item.id).map(|(_, id)| *id);
    }
    if !items.iter().any(|i| matches!(i.state.as_str(), "working" | "checks" | "talking")) {
        return Ok(items);
    }
    let projects = with_db(&db, |c| db::list_projects(c, true))?;
    let claude = home(app)?.join(".claude");
    let usage = crate::commands::settings::usage_dir(app)?;
    for item in items.iter_mut().filter(|i| matches!(i.state.as_str(), "working" | "checks" | "talking")) {
        // Workers and conversations start in the project's main folder (`start_worker`), so their transcript is there,
        // unless the project's folders changed since; `session_dir` then finds it where it is.
        let (Some(s), Some(p)) = (&item.worker_session_id, projects.iter().find(|p| p.id == item.project_id)) else { continue };
        let dir = sessions::session_dir(&claude, &main_folder(app, p)?, s);
        let path = dir.join(format!("{s}.jsonl"));
        item.step = sessions::last_intent(&path, STEP_CHARS);
        (item.agent_working, item.agent_asking, item.agent_asked, item.agent_tokens) = sessions::turn(&dir, s);
        // A compaction run by hand, between turns, leaves the transcript idle; it still counts as work, so the item is
        // never judged stopped.
        item.agent_compacting = crate::usage::compacting(&usage, &dir, s);
        item.agent_working |= item.agent_compacting;
        item.agent_context_window = crate::usage::context_window(&usage, s);
        // An agent without a terminal is answered by its open requests, so the page shows the one Submit answers
        // (`agent::waiting`), not the transcript's newest. A permission prompt is never in the transcript: read it
        // from the pane, as notify.rs `check_sessions` does.
        match item.worker_pane.as_deref() {
            Some(pane) if crate::agent::is_json(pane) => {
                if let Ok(asked) = with_db(&db, |c| crate::agent::waiting(c, pane)) {
                    item.agent_asking = json_asking(item.agent_asking, item.agent_asked.is_some(), asked.is_some());
                    item.agent_asked = asked;
                }
            }
            Some(pane) if !item.agent_asking => item.agent_asking = crate::tmux::prompting(pane).unwrap_or(false),
            _ => {}
        }
        let stop = crate::usage::stop_failure(&usage, &dir, s);
        let moves = stop.as_deref() == Some("rate_limit") && item.worker_pane.as_deref().is_some_and(|pane| can_move(app, p.automatic, pane));
        let goes_on = item.agent_working || with_db(&db, |c| db::awaits_github(c, item.id))?;
        let stopped = item.state == "working"
            && has_stopped(goes_on, item.agent_asking, report_path(app, item.id)?.exists(), || turn_stopped(&usage, &dir, s));
        item.agent_blocked = sessions::blocked_reason(item.agent_asking, stop.as_deref(), moves, stopped);
    }
    Ok(items)
}
