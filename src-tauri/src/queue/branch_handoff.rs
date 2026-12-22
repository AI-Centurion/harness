//! Handing a pull request follow-up to the agent already running on its branch, instead of adding an item for it.

use super::*;

/// The item of project `project` whose agent runs on pull request branch `branch` in `folder` (`branch_agent`).
pub(super) fn live_branch_agent(
    app: &AppHandle,
    project: &db::Project,
    folder: &str,
    branch: &str,
) -> Result<Option<i64>, String> {
    let items = with_db(&app.state::<Db>(), |c| db::queue_items(c, &project.id))?;
    Ok(branch_agent(&items, folder, branch, repo_folder).map(|i| i.id))
}

const PR_FOLLOW_UP: &str = prompts::text(include_str!("../../../prompts/messages/pr-follow-up.md"));

/// Leaves item `id`'s agent the brief `md`, titled `title`, of the `kind` follow-up it gets instead of a new item, for
/// `deliver_messages` to post as Harness's, and records a `follow_up` event naming `kind`.
pub(super) fn hand_to_agent(
    c: &rusqlite::Connection,
    id: i64,
    kind: &str,
    title: &str,
    md: &str,
) -> Result<(), String> {
    db::add_pending_message(
        c,
        id,
        &prompts::fill(PR_FOLLOW_UP, &[("title", title), ("brief", md)]),
        true,
    )?;
    db::add_event(c, id, "follow_up", Some(kind))
}
