//! The commands an agent or a script runs as `harness <command>` that work on the app's database and files without the
//! app: `queue add`, `queue cleanup`, `item tick`, `item open-boxes`, `item show` (cli/item_show.rs), `message`, `worktree`,
//! `conversation move` (cli/conversation_move.rs), `automerge stop` (cli/automerge.rs), `comment reply`
//! (cli/comment_reply.rs) and the `timer` commands
//! (cli/timers.rs).

use std::path::Path;

use rusqlite::Connection;

use crate::{db, git, identifier, queue};

mod timers;
pub use timers::*;
mod conversation_move;
pub use conversation_move::*;
mod item_show;
pub use item_show::item_show;
mod automerge;
pub use automerge::*;
mod comment_reply;
pub use comment_reply::comment_reply;

/// The most bytes of free text a tool takes.
pub const MAX_TEXT: usize = 20_000;

/// `harness queue add <file>`, run by a conversation: adds the file's text as an item of the conversation's project,
/// found from `caller_pane`, and prints its number. Writes to the database without the app, whose queue loop starts the
/// item's triager.
pub fn queue_add(args: &[String]) -> Result<i64, String> {
    let (conn, text) = queue_cli(args, "add")?;
    let (project, ..) = conversation(&conn)?;
    let id = db::add_untriaged_item(&conn, &project, &text)?;
    spawned_by_pane(&conn, id, "added")?;
    Ok(id)
}

/// Marks item `id` as spawned by the conversation or worker in this tmux pane (`caller_pane`), as `kind`.
fn spawned_by_pane(conn: &Connection, id: i64, kind: &str) -> Result<(), String> {
    let pane = caller_pane().unwrap_or_default();
    db::pane_item(conn, &pane)?.map_or(Ok(()), |parent| db::set_spawn(conn, id, parent, kind))
}

/// `harness queue cleanup <file>`, run by a conversation or a queue worker on Fable: adds the file's text to the
/// caller's project as a chore, without the user asking, marked as added by that caller, found from `caller_pane`. The app's
/// queue loop starts its triager.
pub fn queue_cleanup(args: &[String]) -> Result<i64, String> {
    let (conn, text) = queue_cli(args, "cleanup")?;
    let pane = caller_pane().ok_or("Not run by Harness: only a Harness conversation or queue worker can add a cleanup item.")?;
    let (project, model, first_line) = db::cleanup_caller(&conn, &pane)?
        .ok_or("This pane is not a Harness conversation or a queue worker at work: only those can add a cleanup item.")?;
    cleanup_allowed(model.as_deref())?;
    let id = db::add_cleanup_item(&conn, &project, &text, &first_line)?;
    spawned_by_pane(&conn, id, "cleanup")?;
    Ok(id)
}

/// Only a conversation or a queue worker Harness started on Fable may queue without the user asking; the model is the one Harness recorded at
/// its start, never one the caller names.
fn cleanup_allowed(model: Option<&str>) -> Result<(), String> {
    if model == Some("fable") {
        return Ok(());
    }
    Err("Only a conversation or queue worker running on Fable may add a cleanup item without the user asking. When the user \
asks for it, add it with `harness-command queue add <file>`."
        .into())
}

/// The database and the trimmed text of `<file>`, for `harness queue <verb> <file>`.
fn queue_cli(args: &[String], verb: &str) -> Result<(Connection, String), String> {
    let [file] = args else { return Err(crate::usage(&format!("queue {verb}"))) };
    let text = read_text(file, "the item's text")?;
    Ok((app_db()?, text))
}

/// The trimmed text of `file`; an error when it cannot be read, is empty (it should hold `what`) or is longer than
/// `MAX_TEXT`.
pub(crate) fn read_text(file: &str, what: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("Could not read {file}: {e}"))?;
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("{file} is empty: write {what} in it."));
    }
    if text.chars().count() > MAX_TEXT {
        return Err(format!("{file} is longer than {} characters.", MAX_TEXT));
    }
    Ok(text.to_string())
}

/// `harness item tick <number> "<box text>"`: ticks the one matching box in queue item `<number>`'s brief file
/// (`tick_brief`). Works on the file and the database, without the app.
pub fn item_tick(args: &[String]) -> Result<(), String> {
    item_tick_in(std::env::var("HOME").ok().as_deref(), args)
}

/// `item_tick` with the home folder `home`, None when HOME is not set.
fn item_tick_in(home: Option<&str>, args: &[String]) -> Result<(), String> {
    let [number, text] = args else { return Err(crate::usage("item tick")) };
    let number = item_number(number)?;
    let home = home.ok_or("HOME is not set.")?;
    let path = brief_path(home, number);
    tick_brief(&app_db_in(home)?, &path, number, text)
}

/// `harness item open-boxes <number>`: prints each unticked box of queue item `<number>`'s brief, one per line, as the
/// text `item_tick` takes. Says so when none is open. Only reads the file.
pub fn item_open_boxes(args: &[String]) -> Result<String, String> {
    item_open_boxes_in(std::env::var("HOME").ok().as_deref(), args)
}

/// `item_open_boxes` with the home folder `home`, None when HOME is not set.
fn item_open_boxes_in(home: Option<&str>, args: &[String]) -> Result<String, String> {
    let [number] = args else { return Err(crate::usage("item open-boxes")) };
    let number = item_number(number)?;
    brief_open_boxes(&brief_path(home.ok_or("HOME is not set.")?, number), number)
}

/// Each unticked box of item `number`'s brief file at `path`, one per line, as the text `tick_brief` takes, or that
/// none is open. Only reads the file.
pub fn brief_open_boxes(path: &Path, number: i64) -> Result<String, String> {
    let brief = std::fs::read_to_string(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("Item {number} has no brief file."),
        _ => format!("Could not read {}: {e}", path.display()),
    })?;
    let open = queue::open_boxes(&brief);
    Ok(if !open.is_empty() {
        open.join("\n")
    } else if queue::has_boxes(&brief) {
        format!("Every box in item {number}'s brief is ticked.")
    } else {
        format!("Item {number}'s brief has no boxes.")
    })
}

/// Item `number`'s brief file under home folder `home`: src-tauri queue/brief_files.rs `brief_path`, under `data_dir` on
/// macOS.
fn brief_path(home: &str, number: i64) -> std::path::PathBuf {
    app_data(home).join(format!("queue-briefs/{number}.md"))
}

/// A queue item's number written as `12`, `#12` or `T12`.
pub fn item_number(word: &str) -> Result<i64, String> {
    word.trim_start_matches(['#', 'T', 't']).parse().map_err(|_| format!("{word} is not a queue item number."))
}

/// `harness message <number> "<text>"`, run from outside the app (a launchd or cron job, a script): leaves `<text>` for
/// conversation `<number>`, and the app's queue loop posts it there as if the user had typed it (queue.rs
/// `deliver_messages`). Works on the database, without the app.
pub fn message_cli(args: &[String]) -> Result<String, String> {
    message_in(std::env::var("HOME").ok().as_deref(), args)
}

/// `message_cli` with the home folder `home`, None when HOME is not set.
fn message_in(home: Option<&str>, args: &[String]) -> Result<String, String> {
    let [number, text] = args else { return Err(crate::usage("message")) };
    let number = item_number(number)?;
    let text = text.trim();
    if text.is_empty() {
        return Err("The message is empty.".into());
    }
    if text.chars().count() > MAX_TEXT {
        return Err(format!("The message is longer than {} characters.", MAX_TEXT));
    }
    let conn = app_db_in(home.ok_or("HOME is not set.")?)?;
    let Ok(item) = db::queue_item(&conn, number) else {
        // Ending a conversation archives it and keeps its state, so only the archive tells an ended one apart.
        let ended = db::archived_item(&conn, number).is_ok_and(|i| i.state == "talking");
        return Err(if ended { format!("Conversation {number} has ended.") } else { format!("There is no queue item {number}.") });
    };
    if item.state != "talking" {
        return Err(format!("Item {number} is not a conversation."));
    }
    db::add_pending_message(&conn, number, text, true)?;
    Ok(format!("Left the message for conversation {number}; Harness posts it there within a few seconds while it runs."))
}

/// `harness queue move <number> <project name or id>`: moves queue item `<number>` to the bottom of that project's
/// queue, to be triaged again there (`move_item`). Works on the database, without the app; its queue loop starts the
/// triager.
pub fn queue_move(args: &[String]) -> Result<String, String> {
    queue_move_in(std::env::var("HOME").ok().as_deref(), args)
}

/// `queue_move` with the home folder `home`, None when HOME is not set.
fn queue_move_in(home: Option<&str>, args: &[String]) -> Result<String, String> {
    let [number, project] = args else { return Err(crate::usage("queue move")) };
    let number = item_number(number)?;
    let conn = app_db_in(home.ok_or("HOME is not set.")?)?;
    let target = find_project(&db::visible_projects(&conn, false)?, project)?.id.clone();
    let to = queue::move_item(&conn, number, &target, None)?;
    Ok(format!("Moved item {number} to the bottom of {}'s queue; it is triaged again there.", to.name))
}

/// `harness queue projects`: the projects that are neither archived nor hidden, one a line (`project_lines`).
pub fn queue_projects(args: &[String]) -> Result<String, String> {
    queue_projects_in(std::env::var("HOME").ok().as_deref(), args)
}

/// `queue_projects` with the home folder `home`, None when HOME is not set.
fn queue_projects_in(home: Option<&str>, args: &[String]) -> Result<String, String> {
    if !args.is_empty() {
        return Err(crate::usage("queue projects"));
    }
    let conn = app_db_in(home.ok_or("HOME is not set.")?)?;
    Ok(project_lines(&db::visible_projects(&conn, false)?))
}

/// The project among `projects` whose id is `word`, or else the one whose name is `word`, ignoring case; an error
/// listing them all when none is, or more than one.
fn find_project<'a>(projects: &'a [db::Project], word: &str) -> Result<&'a db::Project, String> {
    if let Some(p) = projects.iter().find(|p| p.id == word) {
        return Ok(p);
    }
    let named: Vec<&db::Project> = projects.iter().filter(|p| p.name.to_lowercase() == word.to_lowercase()).collect();
    match named[..] {
        [p] => Ok(p),
        [] => Err(format!("No project is named {word}. The projects:\n{}", project_lines(projects))),
        _ => Err(format!("More than one project is named {word}; name it by its id. The projects:\n{}", project_lines(projects))),
    }
}

/// `projects` one a line: id, name, and the paths of its project contexts.
fn project_lines(projects: &[db::Project]) -> String {
    let line = |p: &db::Project| format!("{}  {}  {}", p.id, p.name, p.context_paths().join(", ")).trim_end().to_string();
    projects.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// Ticks the one box matching `text` in item `number`'s brief file at `path` (queue.rs `tick`), changing nothing else in
/// it, then moves the item's `updated_at`, so the brief open in the app shows the tick on its next poll.
pub fn tick_brief(conn: &Connection, path: &Path, number: i64, text: &str) -> Result<(), String> {
    let brief = std::fs::read_to_string(path).map_err(|e| format!("Could not read the ticket of item {number} at {}: {e}", path.display()))?;
    let ticked = queue::tick(&brief, text)?;
    std::fs::write(path, ticked).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    db::touch_queue_item(conn, number)
}

/// The app's database, opened from outside the app.
pub(crate) fn app_db() -> Result<Connection, String> {
    app_db_in(&std::env::var("HOME").map_err(|_| "HOME is not set.".to_string())?)
}

/// The app's data folder under home folder `home`: `data_dir` on macOS.
pub fn app_data(home: &str) -> std::path::PathBuf {
    Path::new(home).join(format!("Library/Application Support/{}", identifier()))
}

/// What an agent's Bash sandbox, which may block the app's files and its socket, leaves to try when a command fails.
pub(crate) const RETRY_WITHOUT_SANDBOX: &str = "Try again with the Bash sandbox off.";

/// The app's database under home folder `home`.
pub(crate) fn app_db_in(home: &str) -> Result<Connection, String> {
    let path = app_data(home).join("harness.db");
    db::open_existing(&path).map_err(|e| format!("Could not open {}: {e}. {RETRY_WITHOUT_SANDBOX}", path.display()))
}

/// `harness worktree`, run by a queue worker or by a conversation and its agents, found from `caller_pane`: a worker's
/// answer comes from `worker_worktree`; a conversation's from `conversation_worktree`. Its options come first
/// (`worktree_options`), so `--help` takes no tree.
pub fn worktree_cli(args: &[String]) -> Result<String, String> {
    if let Some(help) = worktree_options(args)? {
        return Ok(help);
    }
    let pane = caller_pane().ok_or("Not run by Harness: only a Harness worker or conversation can take a working tree.")?;
    let conn = app_db()?;
    let item = db::pane_item(&conn, &pane)?.map(|id| db::queue_item(&conn, id)).transpose()?;
    let item = item.ok_or("This pane is not a Harness worker or conversation: only those can take a working tree.")?;
    if item.state != "talking" {
        return worker_worktree(&conn, &item);
    }
    let [branch] = args else { return Err(crate::usage("worktree")) };
    conversation_worktree(&conn, &item, branch)
}

/// The help `worktree` prints for `--help` or `-h` among `args`; an error for any other word starting with `-`, which
/// would otherwise be taken for a branch; None when there is neither.
fn worktree_options(args: &[String]) -> Result<Option<String>, String> {
    let usage = crate::usage("worktree");
    if args.iter().any(|a| a == "--help" || a == "-h") {
        let about = crate::HARNESS_COMMANDS.iter().find(|c| c.name == "worktree").map_or("", |c| c.about);
        return Ok(Some(format!("{usage}\n\n{about}")));
    }
    match args.iter().find(|a| a.starts_with('-')) {
        Some(flag) => Err(format!("Unknown option {flag}\n{usage}")),
        None => Ok(None),
    }
}

/// `harness worktree` for a queue worker, as `worker_answer` puts it: the working tree it holds (`kept_tree`); else a
/// slot of the pool (queue.rs `take_slot_for`) with its branch checked out (queue.rs `worker_checkout`) and the
/// uncommitted files stashed when its last tree was taken put back (git.rs `pop_stash`), or why there is none, as
/// `try_for_tree` says.
fn worker_worktree(conn: &Connection, item: &db::QueueItem) -> Result<String, String> {
    let branch = item.branch.as_deref().ok_or("This queue item has no branch yet, so there is nothing to check out.")?;
    let home = std::env::var("HOME").map_err(|_| "HOME is not set.".to_string())?;
    let report = report_path(&home, item.id);
    if let Some(tree) = kept_tree(item) {
        return Ok(worker_answer(Path::new(tree), branch, &report, false));
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    let folder = item.pr_folder.clone().or_else(|| git::main_checkout(&cwd)).ok_or("Run it in the repository's folder: Harness cannot tell which repository this is.")?;
    let slot = try_for_tree(conn, item, &|| {
        let size = queue::pool_size(conn)?;
        let hooks = queue::SlotHooks {
            items: &|| db::all_queue_items(conn),
            hold: &|slot| db::set_worktree(conn, item.id, Some(slot)),
            took: &|id, slot| db::take_tree(conn, id, slot),
        };
        queue::take_slot_for(Path::new(&home), queue::SlotRequest { folder: &folder, item, checkout: queue::worker_checkout(item, branch), size, conversation: false, grow: false }, &hooks)
    }, &std::thread::sleep)?;
    let restored = match item.taken_tree.as_deref() {
        Some(taken) => git::pop_stash(&slot, &left_in(taken))?,
        None => false,
    };
    db::forget_taken_tree(conn, item.id)?;
    Ok(worker_answer(&slot, branch, &report, restored))
}

/// The report file of item `id` under home folder `home`, where worker_files.rs `report_path` puts it.
fn report_path(home: &str, id: i64) -> std::path::PathBuf {
    app_data(home).join(format!("queue-reports/{id}.md"))
}

/// How long `worktree` waits between tries while every working tree is in use.
const TRY_EVERY: std::time::Duration = std::time::Duration::from_secs(10);
/// How many tries `worktree` makes: one at once, then one every `TRY_EVERY` for 2 minutes.
const TRIES: u32 = 13;

/// Tries `take` for a working tree, calling `pause` between tries, up to `TRIES` times. Each time it gets none, records
/// on `item` why it waits (which keeps its place in the line). Returns at once with what to do when the disk is too
/// full, and after the last try with why that one got none and how to keep waiting.
fn try_for_tree(conn: &Connection, item: &db::QueueItem, take: &dyn Fn() -> Result<git::Take, String>, pause: &dyn Fn(std::time::Duration)) -> Result<std::path::PathBuf, String> {
    let mut reason = String::new();
    for attempt in 1..=TRIES {
        let disk_full;
        (reason, disk_full) = match take()? {
            git::Take::Got(slot) => return Ok(slot),
            git::Take::Wait(reason) => (reason, false),
            git::Take::DiskFull(reason) => (reason, true),
        };
        db::set_waiting(conn, item.id, Some(&reason))?;
        if disk_full {
            return Err(format!("No working tree: {reason}. Free some disk space, then try again."));
        }
        if attempt < TRIES {
            pause(TRY_EVERY);
        }
    }
    Err(format!("No working tree after 2 minutes: {reason}. Run this command again to keep waiting; this item keeps its place in the line."))
}

/// The working tree `item` still holds: the one recorded on it, while its folder is there.
fn kept_tree(item: &db::QueueItem) -> Option<&str> {
    item.worktree.as_deref().filter(|w| Path::new(w).is_dir())
}

/// The words git.rs `clear_slot` puts in the message of a stash it made in the working tree `tree`.
fn left_in(tree: &str) -> String {
    format!("harness: left in {tree} on ")
}

/// What `harness worktree` tells a worker working in `tree` with `branch` checked out, writing its report to `report`;
/// `restored`: its uncommitted files were put back.
fn worker_answer(tree: &Path, branch: &str, report: &Path, restored: bool) -> String {
    let restored = if restored { "\nYour uncommitted files were restored." } else { "" };
    format!("Folder: {}\nBranch: {branch}\nReport file: {}{restored}\nWork only in that folder.", tree.display(), report.display())
}

/// `harness worktree <branch>`, run by a conversation or its agents in a repository's folder: gets a
/// working tree of that repository with `<branch>` checked out (`take_for_conversation`), and returns its path. While
/// there is none, it waits and tries again, as `try_for_tree` does.
// shortcut: a conversation holds one slot; a second `harness worktree` switches that slot to the new branch, or, when it
// has unsaved work, moves the hold to another slot, so the first can be taken, even while an agent still works there.
// Store several per item if conversations run parallel agents.
fn conversation_worktree(conn: &Connection, item: &db::QueueItem, branch: &str) -> Result<String, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    // The main checkout, also when run inside a linked working tree, so the pool is the repository's.
    let folder = git::main_checkout(&cwd).ok_or_else(|| format!("{} is not in a git repository.", cwd.display()))?;
    let home = std::env::var("HOME").map_err(|_| "HOME is not set.".to_string())?;
    let slot = try_for_tree(conn, item, &|| take_for_conversation(conn, item.id, Path::new(&home), &folder, branch), &std::thread::sleep)?;
    Ok(slot.display().to_string())
}

/// One try for a working tree of the repository at `folder` with `branch` checked out, made from the default branch if
/// it does not exist, for conversation `id`; records the tree on it, which ends its wait. The tree it already holds
/// comes first (queue.rs `reuse_slot_for`), whoever waits, as that takes nothing from the others. Otherwise a slot of
/// the pool under home folder `home` (queue.rs `take_slot_for`), once no other conversation has waited longer.
fn take_for_conversation(conn: &Connection, id: i64, home: &Path, folder: &str, branch: &str) -> Result<git::Take, String> {
    let hooks = queue::SlotHooks {
        items: &|| db::all_queue_items(conn),
        hold: &|slot| db::set_worktree(conn, id, Some(slot)),
        took: &|id, slot| db::take_tree(conn, id, slot),
    };
    // Read on each try: its tree may have changed since the last one.
    let item = db::queue_item(conn, id)?;
    if let Some(tree) = kept_tree(&item) {
        if let Some(take) = queue::reuse_slot_for(home, folder, id, tree, branch, &hooks)? {
            return Ok(take);
        }
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    if !queue::conversations_turn(&db::all_queue_items(conn)?, id, now) {
        return Ok(git::Take::Wait("another conversation has waited longer".to_string()));
    }
    let size = queue::pool_size(conn)?;
    queue::take_slot_for(home, queue::SlotRequest { folder, item: &item, checkout: git::Checkout::Branch(branch), size, conversation: true, grow: false }, &hooks)
}

/// The tmux pane, or the `json:` handle of the agent without a terminal (agent.rs `start`), this command runs in.
pub(crate) fn caller_pane() -> Option<String> {
    std::env::var("HARNESS_PANE").or_else(|_| std::env::var("TMUX_PANE")).ok().filter(|p| !p.is_empty())
}

/// The app's database, and the queue worker or conversation this command runs in.
pub(crate) fn calling_item() -> Result<(Connection, i64), String> {
    let pane = caller_pane().ok_or("not run by a Harness worker or conversation, so nobody would get the results")?;
    let conn = app_db()?;
    let item = db::pane_item(&conn, &pane)?.ok_or("this pane is not a Harness worker or conversation, so nobody would get the results")?;
    Ok((conn, item))
}

/// The conversation in this tmux pane (`caller_pane`): its project, model and first line.
fn conversation(conn: &Connection) -> Result<(String, Option<String>, String), String> {
    let pane = caller_pane().ok_or("Not run by Harness: only a Harness conversation can add a queue item.")?;
    db::talking_conversation(conn, &pane)?.ok_or_else(|| "This pane is not a Harness conversation: only a conversation can add a queue item.".into())
}

#[cfg(test)]
mod tests;
