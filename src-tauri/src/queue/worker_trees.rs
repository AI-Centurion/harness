//! A worker's working trees, its branch, and the session it runs in.

use super::*;

/// The pull requests of `conflict` item `item` in the repository at `folder`, each with the working tree an earlier item
/// built it in (`worktree`) when that tree still has its branch checked out and nothing uncommitted. Saves them on the
/// item, so no other item takes those trees while it lives (`held_by_another`), and its brief, which names them.
pub(super) fn own_trees(
    app: &AppHandle,
    item: &QueueItem,
    folder: &str,
) -> Result<Vec<db::MergedPr>, String> {
    let db = app.state::<Db>();
    let mut prs = item.merged_prs.clone();
    for pr in &mut prs {
        pr.worktree = pr_tree(app, folder, pr, item.id)?;
    }
    with_db(&db, |c| {
        db::update_merged_item(
            c,
            item.id,
            &item.text,
            item.description.as_deref().unwrap_or(&item.text),
            &prs,
        )
    })?;
    std::fs::write(brief_path(app, item.id)?, conflict_brief(&prs))
        .map_err(|e| format!("Could not save the ticket: {e}"))?;
    Ok(prs)
}

/// The working tree an item other than `id` built pull request `pr` of the repository at `folder` in, when it still
/// has the pull request's branch checked out and nothing uncommitted.
pub(super) fn pr_tree(
    app: &AppHandle,
    folder: &str,
    pr: &db::MergedPr,
    id: i64,
) -> Result<Option<String>, String> {
    let trees = with_db(&app.state::<Db>(), |c| {
        db::pr_worktrees(c, folder, pr.number, &pr.branch, id)
    })?;
    Ok(trees
        .into_iter()
        .find(|w| crate::git::on_branch(Path::new(w), &pr.branch)))
}

/// `base`, or else `base-2`, `base-3` and so on: the first name that is no branch in the repository at `folder` nor on
/// its GitHub remote, so a new item never picks up another item's branch.
// shortcut: a remote that cannot be reached counts as having no such branch; the push then fails and the worker reports it.
pub(super) fn free_branch(folder: &Path, base: &str) -> String {
    let git = |args: &[&str]| crate::git::run("git", folder, args);
    let taken = |b: &str| {
        let r = format!("refs/heads/{b}");
        git(&["rev-parse", "--verify", "--quiet", &r]).is_ok()
            || git(&["ls-remote", "--heads", "origin", &r]).is_ok_and(|o| !o.trim().is_empty())
    };
    std::iter::once(base.to_string())
        .chain((2..).map(|n| format!("{base}-{n}")))
        .find(|b| !taken(b))
        .unwrap_or_default()
}

/// Whether Settings say new workers and conversations run without a terminal (agent.rs).
pub(super) fn json_agents(app: &AppHandle) -> Result<bool, String> {
    Ok(with_db(&app.state::<Db>(), crate::commands::settings::read_settings)?.agent_mode == "json")
}

/// Starts `command` (`exec claude …`) as session `name`: with `json`, as a `claude -p` agent whose first message is
/// `prompt`, replacing one of that name still running; otherwise in tmux, where `command` carries the prompt itself.
pub(super) fn start_session(
    app: &AppHandle,
    json: bool,
    name: &str,
    folder: &str,
    login: &accounts::Login,
    command: &str,
    prompt: &str,
) -> Result<String, String> {
    if !json {
        return tmux::start_worker(name, folder, login, command);
    }
    let handle = format!("{}{name}", crate::agent::PREFIX);
    crate::agent::stop(&handle)?;
    // Before the start, so the new process's first lines are read.
    with_db(&app.state::<Db>(), |c| crate::agent::reset(c, &handle))?;
    crate::agent::start(name, folder, login, command, Some(prompt))
}

/// Takes a slot of the pool for item `item` (`take_slot_for`) and checks `branch` out there: detached at
/// GitHub's tip for a pull request's follow-up, which may find the branch checked out elsewhere. Records the slot on the
/// item before the pool lets go, or why it waits for one. `now`: a "do it now" start, which may grow the pool. Call it
/// holding `STARTING`.
pub(super) fn take_slot(
    app: &AppHandle,
    folder: &str,
    item: &QueueItem,
    branch: &str,
    now: bool,
) -> Result<crate::git::Take, String> {
    let db = app.state::<Db>();
    let checkout = worker_checkout(item, branch);
    let size = with_db(&db, pool_size)?;
    let hooks = SlotHooks {
        items: &|| with_db(&db, db::all_queue_items),
        hold: &|slot| with_db(&db, |c| db::set_worktree(c, item.id, Some(slot))),
        took: &|id, slot| with_db(&db, |c| db::take_tree(c, id, slot)),
    };
    let take = take_slot_for(
        &home(app)?,
        folder,
        item,
        checkout,
        size,
        false,
        now,
        &hooks,
    )?;
    if let crate::git::Take::Wait(reason) = &take {
        with_db(&db, |c| db::set_waiting(c, item.id, Some(reason)))?;
    }
    Ok(take)
}
