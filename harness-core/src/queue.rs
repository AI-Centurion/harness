//! The parts of the queue that `harness worktree` and `harness item tick` use, run by the app and by harness-command:
//! the size of the working tree pool, taking a slot of one for an item, and ticking a box of a brief. The rest of the
//! queue, which needs the app, is in the app's queue.rs.

use std::path::Path;

use crate::db::{self, QueueItem};
use crate::sessions;

/// The "Working trees" setting: how many working trees the pool keeps (`TREES_MIN` to `TREES_MAX`), for queue workers
/// and conversations alike.
pub const WORKING_TREES_TOTAL: &str = "working_trees_total";
pub const TREES_MIN: usize = 4;
pub const TREES_MAX: usize = 16;

/// The saved total of working trees, within `TREES_MIN` to `TREES_MAX`; 8 until the user sets it.
pub fn working_trees_total(c: &rusqlite::Connection) -> Result<usize, String> {
    let saved = db::get_setting(c, WORKING_TREES_TOTAL)?
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    Ok(saved.clamp(TREES_MIN, TREES_MAX))
}

/// How many working trees the pool (git.rs `pool`) keeps: the saved total (`working_trees_total`).
pub fn pool_size(c: &rusqlite::Connection) -> Result<usize, String> {
    working_trees_total(c)
}

/// The kinds of the items the Code quality menu of a pull request adds, each running one step on it in a pull request
/// into its branch: unit test coverage, splitting large files, mutation testing, the clean code refactor, and
/// `deklonk`, all of them at once. A pull request has at most one of them live at a time.
pub const CODE_QUALITY: &[&str] = &["tests", "split", "mutation", "clean", "deklonk"];

/// Whether an item of kind `kind` is a code-quality item (`CODE_QUALITY`).
pub fn is_code_quality(kind: Option<&str>) -> bool {
    kind.is_some_and(|k| CODE_QUALITY.contains(&k))
}

/// How `item`'s worker has `branch` checked out: detached at GitHub's tip for follow-up work on a pull request, which
/// may have its branch checked out in another working tree; else as a branch of its own.
pub fn worker_checkout<'a>(item: &QueueItem, branch: &'a str) -> crate::git::Checkout<'a> {
    if matches!(item.kind.as_deref(), Some("checks" | "conflict" | "change"))
        || is_code_quality(item.kind.as_deref())
    {
        crate::git::Checkout::Detached(branch)
    } else {
        crate::git::Checkout::Branch(branch)
    }
}

/// Takes a slot of the pool (git.rs `take_slot`, `pool`), which keeps `size` slots, for the repository at `folder` for
/// `item`, named for its agent: a queue worker's, or a conversation's when `conversation` (cli.rs `harness worktree`).
/// `grow`: a "do it now" start. A conversation or a growing take reads the disk first and, when it is below `LOW_DISK`,
/// removes the ignored files of every free slot (git.rs `clean_pools`) before it decides; a conversation then waits
/// while the disk is still too full. A slot is held while another item that is queued, at work, waiting on its checks,
/// in review or talking has it (`hooks.items`, read inside the pool's lock). When every slot is held, the tree of the
/// queue worker idle longest goes to `item` (`take_idle_tree`); a conversation's tree never does.
#[allow(clippy::too_many_arguments)]
pub fn take_slot_for(
    home: &Path,
    folder: &str,
    item: &QueueItem,
    checkout: crate::git::Checkout,
    size: usize,
    conversation: bool,
    grow: bool,
    hooks: &SlotHooks,
) -> Result<crate::git::Take, String> {
    let held = |p: &Path| hooks.holder(item.id, p);
    let mut free = if conversation || grow {
        crate::git::free_space(home)
    } else {
        None
    };
    if free.is_some_and(|f| f < crate::git::LOW_DISK) {
        free = clean_pools(home, &held).1;
    }
    let root = crate::git::pool(home);
    let need = crate::git::Need {
        size,
        grow,
        disk: conversation,
        free,
        agent: item.agent_name.as_deref(),
    };
    let take = || {
        crate::git::take_slot(Path::new(folder), &root, checkout, need, &held, &|p| {
            (hooks.hold)(&p.to_string_lossy())
        })
    };
    match take()? {
        crate::git::Take::Wait(reason)
            if !(conversation && reason.starts_with(crate::git::DISK_TOO_FULL)) =>
        {
            match take_idle_tree(&root, &home.join(".claude"), size, item.id, hooks)? {
                Ok(()) => take(),
                Err(kept) => Ok(crate::git::Take::Wait(format!("{reason}{kept}"))),
            }
        }
        got => Ok(got),
    }
}

/// How `take_slot_for` reads and writes the queue: `items` reads it, `hold` records a slot on the item that takes it,
/// and `took(id, slot)` records on item `id` that its idle worker lost `slot`.
pub struct SlotHooks<'a> {
    pub items: &'a dyn Fn() -> Result<Vec<QueueItem>, String>,
    pub hold: &'a dyn Fn(&str) -> Result<(), String>,
    pub took: &'a dyn Fn(i64, &str) -> Result<(), String>,
}

impl SlotHooks<'_> {
    /// Which item other than `id` holds the working tree `path` (`holder`); a queue that cannot be read holds it too.
    fn holder(&self, id: i64, path: &Path) -> Option<String> {
        match (self.items)() {
            Ok(items) => holder(&items, id, path),
            Err(e) => Some(format!("a queue Harness could not read ({e})")),
        }
    }
}

/// Checks `branch` out in the slot `tree` that item `id` already holds, for the repository at `folder` (git.rs
/// `reuse_slot`). None when that slot cannot be reused.
pub fn reuse_slot_for(
    home: &Path,
    folder: &str,
    id: i64,
    tree: &str,
    branch: &str,
    hooks: &SlotHooks,
) -> Result<Option<crate::git::Take>, String> {
    crate::git::reuse_slot(
        Path::new(folder),
        &crate::git::pool(home),
        Path::new(tree),
        branch,
        &|p| hooks.holder(id, p),
        &|p| (hooks.hold)(&p.to_string_lossy()),
    )
}

/// Takes the tree of the queue worker of pool `root` (keeping `size` slots) idle longest (`idle_longest`) for item `id`:
/// git.rs `release_slot` stashes its uncommitted files and refuses while a program runs in it. A worker whose session
/// under `claude` is mid-turn, or whose turn cannot be read, keeps its tree (`worker_in_turn`). Ok(Err) says why no
/// tree came free, as words to add to the reason the take waits.
fn take_idle_tree(
    root: &Path,
    claude: &Path,
    size: usize,
    id: i64,
    hooks: &SlotHooks,
) -> Result<Result<(), String>, String> {
    let items = (hooks.items)()?;
    let Some((owner, slot)) = idle_longest(&items, id, root, &|i| worker_in_turn(claude, i)) else {
        return Ok(Err(String::new()));
    };
    let in_use =
        crate::git::process_folders().map_or(true, |f| crate::git::runs_in(&f, Path::new(slot)));
    if let Err(e) = crate::git::release_slot(root, size, Path::new(slot), in_use) {
        return Ok(Err(format!("; T{owner} is idle but keeps its tree: {e}")));
    }
    (hooks.took)(owner, slot)?;
    Ok(Ok(()))
}

/// Whether `item`'s worker session, read from its transcript under `claude` as the page reads it (`list_all`), is
/// mid-turn. With no session or no transcript to read, it counts as mid-turn: taking a busy worker's tree loses its
/// work, while waiting only delays the next item.
fn worker_in_turn(claude: &Path, item: &QueueItem) -> bool {
    let (Some(s), Some(w)) = (item.worker_session_id.as_deref(), item.worktree.as_deref()) else {
        return true;
    };
    sessions::in_turn(&sessions::session_dir(claude, w, s), s)
}

/// The item other than `id` whose worker has been idle longest in a slot of pool `root`, and that slot: waiting on its
/// checks or in review and not mid-turn (`in_turn`), the least recently changed first.
fn idle_longest<'a>(
    items: &'a [QueueItem],
    id: i64,
    root: &Path,
    in_turn: &dyn Fn(&QueueItem) -> bool,
) -> Option<(i64, &'a str)> {
    let in_pool = |w: &str| {
        crate::git::is_slot(Path::new(w))
            && Path::new(w)
                .parent()
                .is_some_and(|p| crate::git::real(p) == crate::git::real(root))
    };
    items
        .iter()
        .filter(|i| i.id != id && matches!(i.state.as_str(), "checks" | "review"))
        .filter_map(|i| i.worktree.as_deref().filter(|w| in_pool(w)).map(|w| (i, w)))
        .filter(|(i, _)| !in_turn(i))
        .min_by(|(a, _), (b, _)| a.updated_at.cmp(&b.updated_at))
        .map(|(i, w)| (i.id, w))
}

/// Removes the ignored files of every free slot of the pool (git.rs `clean_pools`); returns the free space before and
/// after.
pub fn clean_pools(
    home: &Path,
    held: &dyn Fn(&Path) -> Option<String>,
) -> (Option<u64>, Option<u64>) {
    crate::git::clean_pools(&crate::git::pool(home), held)
}

/// Which item other than `id` that is queued, at work, waiting on its checks, in review or talking, and not archived (its
/// worker is closed then), holds the working tree `path` (its own, or one a `conflict` item resolves a pull request's
/// conflicts in), as `T<number> <name>`. A slot is held under its name from before slots were named for agents too
/// (git.rs `same_slot`).
pub fn holder(items: &[QueueItem], id: i64, path: &Path) -> Option<String> {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let held =
        |w: &str| real(Path::new(w)) == real(path) || crate::git::same_slot(Path::new(w), path);
    let i = items.iter().find(|i| {
        i.id != id
            && i.archived_at.is_none()
            && matches!(
                i.state.as_str(),
                "queued" | "working" | "checks" | "review" | "talking"
            )
            && (i.worktree.as_deref().is_some_and(held)
                || i.merged_prs
                    .iter()
                    .filter_map(|pr| pr.worktree.as_deref())
                    .any(held))
    })?;
    let name = i
        .name
        .as_deref()
        .or(i.description.as_deref())
        .unwrap_or(&i.text);
    Some(format!(
        "T{} {}",
        i.id,
        name.chars().take(40).collect::<String>().trim()
    ))
}

/// Whether conversation `id` may take a slot now: no other conversation has waited for one longer (`waiting_since`).
// shortcut: a conversation whose `harness worktree` was stopped keeps its place for `ABANDONED` seconds and blocks the
// others that long; give waiters a heartbeat if that hurts.
pub fn conversations_turn(items: &[QueueItem], id: i64, now: i64) -> bool {
    const ABANDONED: i64 = 30 * 60;
    let mine = items
        .iter()
        .find(|i| i.id == id)
        .and_then(|i| i.waiting_since)
        .unwrap_or(now);
    !items.iter().any(|i| {
        i.id != id
            && i.state == "talking"
            && i.waiting_since
                .is_some_and(|s| s < mine && now - s < ABANDONED)
    })
}

/// The box lines (`- [ ] …`, `- [x] …`) of a brief: each one's line index, whether it is ticked, and its text.
fn boxes(brief: &str) -> impl Iterator<Item = (usize, bool, &str)> {
    brief
        .split_inclusive('\n')
        .enumerate()
        .filter_map(|(i, l)| {
            let l = l.trim_start();
            let (ticked, text) = match l.strip_prefix("- [ ]") {
                Some(t) => (false, t),
                None => (
                    true,
                    l.strip_prefix("- [x]")
                        .or_else(|| l.strip_prefix("- [X]"))?,
                ),
            };
            Some((i, ticked, text.trim()))
        })
}

/// Ticks the one unchecked box (`- [ ] …` line) of `brief` whose text is `text`, or, when none is, the one that contains
/// it: rewrites that line's `[ ]` to `[x]` and leaves every other character as it was. Err says why when no box or
/// several match.
pub fn tick(brief: &str, text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Give the text of the box to tick.".into());
    }
    let lines: Vec<&str> = brief.split_inclusive('\n').collect();
    let boxes: Vec<(usize, bool, &str)> = boxes(brief).collect();
    let open: Vec<&(usize, bool, &str)> = boxes.iter().filter(|b| !b.1).collect();
    let exact: Vec<_> = open.iter().filter(|b| b.2 == text).collect();
    let found: Vec<_> = if exact.is_empty() {
        open.iter().filter(|b| b.2.contains(text)).collect()
    } else {
        exact
    };
    match found.as_slice() {
        [b] => {
            let mut out = lines.iter().map(|l| l.to_string()).collect::<Vec<_>>();
            out[b.0] = out[b.0].replacen("- [ ]", "- [x]", 1);
            Ok(out.concat())
        }
        [] if boxes.iter().any(|b| b.1 && b.2.contains(text)) => {
            Err(format!("The box \"{text}\" is ticked already."))
        }
        [] => Err(format!("No unticked box matches \"{text}\".")),
        _ => Err(format!(
            "{} unticked boxes match \"{text}\"; give more of the text: {}",
            found.len(),
            found
                .iter()
                .map(|b| format!("\"{}\"", b.2))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Moves queued or held item `id` to the bottom of project `project`'s queue and back to Triaging under
/// `triager_session_id`, and returns that project; with no session, the app's queue loop starts its triager
/// (`db::untriaged`). Refused when the project does not exist, the item is in it already, or the item is not queued or
/// held (`refuse_move`). The one path every move takes: the Move menu, the chat tool `move_task` (tools.rs), a triager's
/// `move_to` (the app's queue.rs `record_triage_move`) and `harness queue move` (cli.rs `queue_move`).
pub fn move_item(
    c: &rusqlite::Connection,
    id: i64,
    project: &str,
    triager_session_id: Option<&str>,
) -> Result<db::Project, String> {
    let to = db::list_projects(c, true)?
        .into_iter()
        .find(|p| p.id == project)
        .ok_or(format!("No project with id {project}."))?;
    let item = db::queue_item(c, id).map_err(|_| format!("There is no queue item {id}."))?;
    refuse_move(id, &item.state, &item.project_id, &to)?;
    db::move_queue_item_to_project(c, id, &to.id, triager_session_id)?;
    Ok(to)
}

/// Refuses to move item `id`, in `state` and in project `from`, to `to` when it is there already or is not queued or
/// held: a worker has it, or it is a conversation.
pub fn refuse_move(id: i64, state: &str, from: &str, to: &db::Project) -> Result<(), String> {
    if from == to.id {
        return Err(format!("Item {id} is already in {}.", to.name));
    }
    if !matches!(state, "queued" | "hold") {
        return Err(format!(
            "Item {id} is {state}: only a queued or held item can be moved."
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
