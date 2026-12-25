//! Holding a pull request back from merging while the user has a question to answer.

use super::*;

/// The items whose pull request waited for the user's answer (`note_waiting_for_answer`) when it was last checked (`check_pr`).
/// `busy_branches` holds their pull requests back, so the page and the phone do not call them ready to merge.
static WAITING_FOR_ANSWER: LazyLock<Mutex<HashSet<i64>>> = LazyLock::new(Default::default);

/// Whether item `id` waited for the user's answer at its last check (`note_waiting_for_answer`).
pub(super) fn waiting_for_answer(id: i64) -> bool {
    WAITING_FOR_ANSWER.lock().unwrap_or_else(|e| e.into_inner()).contains(&id)
}

/// Works out whether `item`'s pull request `pr` waits for the user's answer, records it for `waiting_for_answer`, and
/// returns it: its description has an open question (`git::has_open_question`, or cannot be read), or the item's worker
/// waits on the user (`worker_asking`).
pub(super) fn note_waiting_for_answer(app: &AppHandle, item: &QueueItem, pr: &Value) -> Result<bool, String> {
    let waits = pr["body"].as_str().is_none_or(crate::git::has_open_question) || worker_asking(app, item)?;
    let mut waiting = WAITING_FOR_ANSWER.lock().unwrap_or_else(|e| e.into_inner());
    if waits {
        waiting.insert(item.id);
    } else {
        waiting.remove(&item.id);
    }
    Ok(waits)
}

/// Whether the worker of `item` (its lead's, for a nested ticket: `agent_of`) waits on the user: its last turn asked
/// something still unanswered, as an AskUserQuestion or a reply ending in a question. This is read from its transcript,
/// which stays after the worker closed, so a question left with the report still counts.
pub(super) fn worker_asking(app: &AppHandle, item: &QueueItem) -> Result<bool, String> {
    let db = app.state::<Db>();
    let agent = with_db(&db, |c| Ok(agent_of(c, item.clone())))?;
    let Some(session) = agent.worker_session_id.as_deref() else { return Ok(false) };
    let projects = with_db(&db, |c| db::list_projects(c, true))?;
    let Some(project) = projects.iter().find(|p| p.id == agent.project_id) else { return Ok(false) };
    let dir = sessions::session_dir(&home(app)?.join(".claude"), &main_folder(app, project)?, session);
    let (_, asking, asked, _) = sessions::turn(&dir, session);
    match agent.worker_pane.as_deref() {
        Some(pane) => pane_asking(&db, pane, asking, asked.is_some()),
        None => Ok(asking),
    }
}
