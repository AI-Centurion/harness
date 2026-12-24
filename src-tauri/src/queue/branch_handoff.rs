//! Handing a pull request follow-up to the agent already running on its branch, instead of adding an item for it.

use super::*;

/// The item of project `project` whose agent runs on pull request branch `branch` in `folder` (`branch_agent`), on this
/// Mac or on GitHub, where it has no working tree here to tell its repository from. An open conversation on the branch
/// counts as much as a worker.
pub(super) fn live_branch_agent(app: &AppHandle, project: &db::Project, folder: &str, branch: &str) -> Result<Option<QueueItem>, String> {
    let items = with_db(&app.state::<Db>(), |c| db::items_with_conversations(c, &project.id))?;
    let on_github = |i: &QueueItem| i.worker_pane.as_deref().and_then(crate::agent::remote_run).map(|run| run.repository_folder.to_string_lossy().into_owned());
    Ok(branch_agent(&items, folder, branch, |i| repo_folder(i).or_else(|| on_github(i))).cloned())
}

const PR_FOLLOW_UP: &str = prompts::text(include_str!("../../../prompts/messages/pr-follow-up.md"));

/// Leaves item `id`'s agent the brief `md`, titled `title`, of the `kind` follow-up it gets instead of a new item, for
/// `deliver_messages` to post as Harness's, and records a `follow_up` event naming `kind`.
pub(super) fn hand_to_agent(c: &rusqlite::Connection, id: i64, kind: &str, title: &str, md: &str) -> Result<(), String> {
    db::add_pending_message(c, id, &prompts::fill(PR_FOLLOW_UP, &[("title", title), ("brief", md)]), true)?;
    db::add_event(c, id, "follow_up", Some(kind))
}
