//! Reviewing the work agents left in working trees nobody holds: worthless work is deleted, the rest is saved and the
//! user asked about it in a conversation.

use super::*;
use crate::git::LeftoverWork;

/// What the conversation about saved leftover work is told first.
const LEFTOVER_WORK: &str = prompts::text(include_str!("../../../prompts/messages/leftover-work.md"));

/// Leftover work whose diff, or whose files' changes on the default branch, are longer than this is kept unreviewed.
const REVIEW_MAX_DIFF: usize = 200_000;

/// Reviews the leftover work of each slot nobody has held or touched for `LEFTOVER_IDLE`, one at a time. A slot whose
/// review fails keeps its work until the next pass. A development build leaves them alone: its database does not know
/// which slots the installed app's agents hold. Run by `tidy_disk`.
pub(super) fn review_idle_leftovers(app: &AppHandle) {
    let Ok(home) = home(app) else { return };
    if cfg!(debug_assertions) {
        return;
    }
    let root = crate::git::pool(&home);
    let db = app.state::<Db>();
    let held = |p: &Path| match with_db(&db, db::all_queue_items) {
        Ok(items) => holder(&items, -1, p),
        Err(e) => Some(e),
    };
    let slots = crate::git::idle_leftover_slots(&root, crate::git::LEFTOVER_IDLE, std::time::SystemTime::now(), &held);
    for slot in slots.inspect_err(|e| eprintln!("leftover work: {e}")).unwrap_or_default() {
        match review_slot(app, &root, &slot, &held) {
            Ok(done) => eprintln!("leftover work: {}: {done}", slot.display()),
            Err(e) => eprintln!("leftover work: {} keeps its work: {e}", slot.display()),
        }
    }
}

/// Has the leftover work in `slot` of pool `root` reviewed, then deletes it or saves it and starts a conversation about
/// it. Returns what was done, for the log.
fn review_slot(app: &AppHandle, root: &Path, slot: &Path, held: &dyn Fn(&Path) -> Option<String>) -> Result<String, String> {
    let db = app.state::<Db>();
    let repository = crate::git::main_checkout(slot).ok_or("its repository is gone")?;
    let project = match project_of_repository(with_db(&db, |c| db::list_projects(c, false))?, &repository) {
        Some(p) => p,
        None => with_db(&db, db::system_project)?,
    };
    let items = with_db(&db, db::all_queue_items)?;
    let item = last_item_in(&items, slot);
    let work = crate::git::read_leftover_work(slot)?;
    let message = review_message(&work, &crate::git::default_branch_changes(slot, &work)?, item);
    let (keep, reason) = match message {
        Some(message) => ask_reviewer(app, &project, &repository, slot, &message)?,
        None => (true, "It is too long to review without the user.".to_string()),
    };
    if !keep {
        crate::git::delete_leftover_work(root, slot, &work, held)?;
        return Ok(format!("deleted: {reason}"));
    }
    let place = crate::git::save_leftover_work(root, slot, &work, held)?;
    let text = conversation_text(slot, &repository, &reason, &place, item);
    start_conversation(app, &project.id, &text, &[], None, None).map_err(|e| format!("{place}, but no conversation about it could start: {e}"))?;
    Ok(format!("saved, {place}: {reason}"))
}

/// Asks the leftover reviewer `message` about the work in `slot`: whether to keep it, and why.
fn ask_reviewer(app: &AppHandle, project: &db::Project, repository: &str, slot: &Path, message: &str) -> Result<(bool, String), String> {
    let title = slot.file_name().unwrap_or_default().to_string_lossy();
    let role = personas::LEFTOVER_REVIEWER;
    crate::system_runs::recorded(app, role, &title, |session| ask_for_verdict(app, project, role, Path::new(repository), message, session))
}

/// The project of `projects` that has the repository at `repository` as a project context.
pub(super) fn project_of_repository(projects: Vec<db::Project>, repository: &str) -> Option<db::Project> {
    let real = crate::git::real(Path::new(repository));
    projects.into_iter().find(|p| p.project_contexts.iter().any(|f| crate::git::real(Path::new(&f.path)) == real))
}

/// The newest item of `items` that worked in `slot`.
pub(super) fn last_item_in<'a>(items: &'a [QueueItem], slot: &Path) -> Option<&'a QueueItem> {
    let worked_there = |i: &&QueueItem| i.worktree.as_deref().is_some_and(|w| crate::git::same_slot(Path::new(w), slot));
    items.iter().filter(worked_there).max_by_key(|i| i.id)
}

/// What the reviewer is asked about `work`, left by `item`, when the default branch has changed its files by `since`;
/// None when that is too long to review.
pub(super) fn review_message(work: &LeftoverWork, since: &str, item: Option<&QueueItem>) -> Option<String> {
    if work.diff.len().max(since.len()) > REVIEW_MAX_DIFF {
        return None;
    }
    let item = item.map_or("Not known.".to_string(), |i| {
        let state = if i.archived_at.is_some() { "closed" } else { "not finished" };
        format!("T{}, {state}:\n{}", i.id, i.text)
    });
    let since = if since.trim().is_empty() { "Nothing." } else { since };
    Some(format!("## Queue item\n{item}\n\n## Leftover work\n```diff\n{}\n```\n\n## What the default branch changed in these files since\n```diff\n{since}\n```\n", work.diff))
}

/// The first message of the conversation about the work of `slot` that was saved at `place` for `reason`.
pub(super) fn conversation_text(slot: &Path, repository: &str, reason: &str, place: &str, item: Option<&QueueItem>) -> String {
    let tree = slot.file_name().unwrap_or_default().to_string_lossy();
    let item = item.map_or("Which queue item it was for is not known.".to_string(), |i| format!("It was for [T{0}]({QUEUE_LINK}{0}).", i.id));
    let verdict = format!("A review found it may be worth keeping: {reason}");
    prompts::fill(LEFTOVER_WORK, &[("tree", &tree), ("repository", repository), ("verdict", &verdict), ("place", place), ("item", &item)])
}
