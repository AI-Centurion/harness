use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;
use tauri::{AppHandle, Manager, State};

use crate::db;
use crate::{Db, with_db};
use crate::commands::settings::identifier;
use crate::commands::prs::pr_action;
use crate::{agent, attachments, git, personas, queue, tmux, tools};

/// The project's queue in order (see queue.rs).
#[tauri::command]
pub(crate) async fn list_queue(app: AppHandle, project: String) -> Result<Vec<db::QueueItem>, String> {
    tauri::async_runtime::spawn_blocking(move || queue::list(&app, &project)).await.map_err(|e| e.to_string())?
}

/// `limit` of the project's archived items and conversations from `offset`, newest first; discarded ones too with
/// `deleted`; only those whose title contains `search`, ignoring case; with `until_id`, at least down to that item.
#[tauri::command(async)]
pub(crate) fn list_archived_queue(db: State<Db>, project: String, deleted: bool, offset: u32, limit: u32, search: Option<String>, until_id: Option<i64>) -> Result<Vec<db::Archived>, String> {
    let page = db::ArchivePage { offset: offset as usize, limit: limit as usize, search: search.as_deref(), until_id };
    with_db(&db, |c| db::archived_queue_items(c, &project, deleted, &page))
}

/// The project's archived items in figures, narrowed by `filters` (`db::project_metrics`).
#[tauri::command(async)]
pub(crate) fn project_metrics(db: State<Db>, project: String, filters: db::MetricFilters) -> Result<db::Metrics, String> {
    with_db(&db, |c| db::project_metrics(c, &project, &filters))
}

/// The archived items behind one figure of `project_metrics` (`db::metric_items`).
#[tauri::command(async)]
pub(crate) fn metric_items(db: State<Db>, project: String, filters: db::MetricFilters, figure: String) -> Result<Vec<db::Archived>, String> {
    with_db(&db, |c| db::metric_items(c, &project, &filters, &figure))
}

/// The project's archived items' tool calls by tool, narrowed by mode, model and archive dates (`db::tool_counts`).
#[tauri::command(async)]
pub(crate) fn queue_tool_counts(db: State<Db>, project: String, mode: Option<String>, model: Option<String>, from: Option<String>, to: Option<String>) -> Result<Vec<db::ToolCount>, String> {
    with_db(&db, |c| db::tool_counts(c, &project, mode.as_deref(), model.as_deref(), from.as_deref(), to.as_deref()))
}

/// Every project's queue items and conversations; the page takes its workers from them and marks the unseen ones blue.
#[tauri::command]
pub(crate) async fn list_all_queue(app: AppHandle) -> Result<Vec<db::QueueItem>, String> {
    tauri::async_runtime::spawn_blocking(move || queue::list_all(&app)).await.map_err(|e| e.to_string())?
}

/// Starts a conversation in the project, outside the queue, whose first message is `text` with `images` (paths
/// `save_attachment` returned), as the chat persona (`persona` may be None); returns its row, which list_all_queue lists.
#[tauri::command]
pub(crate) async fn start_conversation(app: AppHandle, project: String, text: String, images: Vec<String>, model: Option<String>, persona: Option<String>) -> Result<db::QueueItem, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if text.trim().is_empty() && images.is_empty() {
            return Err("Write what you want to talk about, or add an image.".to_string());
        }
        if !images.iter().all(|i| attachments::is_saved(&app, i)) {
            return Err("An image is no longer on the Mac. Remove it and add it again.".into());
        }
        queue::start_conversation(&app, &project, text.trim(), &images, model.as_deref(), persona.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The project whose queue must empty before this one's starts, and its count of waiting items (see queue::ahead).
#[tauri::command]
pub(crate) async fn queue_ahead(app: AppHandle, project: String) -> Result<Option<(String, usize)>, String> {
    tauri::async_runtime::spawn_blocking(move || queue::ahead(&app, &project)).await.map_err(|e| e.to_string())?
}

/// Whether project `project`'s queue is paused: no new worker starts in it until it is resumed.
#[tauri::command(async)]
pub(crate) fn queue_paused(db: State<Db>, project: String) -> Result<bool, String> {
    Ok(with_db(&db, queue::paused)?.contains(&project))
}

/// Pauses or resumes project `project`'s queue; workers already running carry on either way.
#[tauri::command(async)]
pub(crate) fn set_queue_paused(db: State<Db>, project: String, on: bool) -> Result<(), String> {
    with_db(&db, |c| queue::set_paused(c, &project, on))?;
    queue::nudge();
    Ok(())
}

/// How many of project `project`'s queue items may be worked on at a time (its Work in Progress Limit), and the
/// "Agents in parallel" setting that bounds it.
#[tauri::command(async)]
pub(crate) fn queue_working_limit(db: State<Db>, project: String) -> Result<(usize, usize), String> {
    with_db(&db, |c| {
        let max = queue::agents_at_once(c)?;
        Ok((queue::working_limit(c, &project, max)?, max))
    })
}

/// Caps how many of project `project`'s queue items are worked on at a time; lowering it stops new starts, running
/// workers carry on.
#[tauri::command(async)]
pub(crate) fn set_queue_working_limit(db: State<Db>, project: String, n: usize) -> Result<(), String> {
    with_db(&db, |c| queue::set_working_limit(c, &project, n, queue::agents_at_once(c)?))?;
    queue::nudge();
    Ok(())
}

/// Starts a triager on an item already marked Triaging under `session`; a triager that cannot start marks it failed.
pub(crate) fn start_triager(app: &AppHandle, id: i64, session: &str) -> Result<(), String> {
    let started = start_or_fail(&app.state::<Db>(), id, session, || queue::start(app, id, session));
    // A Triaging item holds back the projects below its own.
    queue::nudge();
    started
}

/// Runs `start`; if it fails, marks item `id` failed with its error, unless a later run has taken the item from
/// `session` (`db::fail_triage`).
fn start_or_fail(db: &Db, id: i64, session: &str, start: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    start().or_else(|e| with_db(db, |c| db::fail_triage(c, id, session, &e)))
}

/// `start_triager` on a thread of its own, so the button that asked returns at once: the start waits on a git fetch
/// behind a lock the whole app shares. The item shows as Triaging meanwhile.
fn spawn_triager(app: &AppHandle, id: i64, session: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(line) = describe_failed_start(id, start_triager(&app, id, &session)) {
            eprintln!("{line}");
        }
    });
}

/// The log line for item `id`'s triager start, when even marking it failed did not work.
fn describe_failed_start(id: i64, started: Result<(), String>) -> Option<String> {
    started.err().map(|e| format!("queue: item {id}: {e}"))
}

/// What Add, Accept, Retry and Request changes share: runs `write`, the button's checks and database writes, off the
/// async runtime, then `start`s the triager of the item and session it returns (`spawn_triager`, which returns at
/// once). An error from `write` reaches the button, and no triager starts.
async fn write_then_triage<H: Send + 'static>(
    app: H,
    write: impl FnOnce(&H) -> Result<(i64, String), String> + Send + 'static,
    start: impl FnOnce(&H, i64, String) + Send + 'static,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (id, session) = write(&app)?;
        start(&app, id, session);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Adds an item at the bottom of the project's queue and starts its triager. `images` are paths `save_attachment`
/// returned; `agent_written` is set by the orchestrator's `add_task`.
#[tauri::command]
pub(crate) async fn add_queue_item(app: AppHandle, project: String, text: String, images: Vec<String>, agent_written: Option<bool>) -> Result<(), String> {
    write_then_triage(
        app,
        move |app| {
            if !images.iter().all(|i| attachments::is_saved(app, i)) {
                return Err("An image of this item is no longer on the Mac. Remove it and add it again.".into());
            }
            record_add(&app.state::<Db>(), &project, &text, &images, agent_written.unwrap_or(false))
        },
        spawn_triager,
    )
    .await
}

/// Writes a new Triaging item with the trimmed `text` and its "add" event; returns its number and its triager's session.
fn record_add(db: &Db, project: &str, text: &str, images: &[String], agent_written: bool) -> Result<(i64, String), String> {
    let text = text.trim();
    if text.is_empty() && images.is_empty() {
        return Err("Write what the work is, or add an image.".to_string());
    }
    let session = uuid::Uuid::new_v4().to_string();
    let item = with_db(db, |c| db::add_queue_item(c, project, text, images, &session, agent_written))?;
    with_db(db, |c| db::add_event(c, item.id, "action", Some("add")))?;
    Ok((item.id, session))
}

/// Adds an item a conversation proposed: Triaging, with its triager started. Refused unless it is still proposed.
#[tauri::command]
pub(crate) async fn confirm_queue_item(app: AppHandle, id: i64) -> Result<(), String> {
    write_then_triage(app, move |app| record_accept(&app.state::<Db>(), id).map(|session| (id, session)), spawn_triager).await
}

/// Moves proposed item `id` to Triaging with its "accept" event; returns its triager's session.
fn record_accept(db: &Db, id: i64) -> Result<String, String> {
    let session = uuid::Uuid::new_v4().to_string();
    with_db(db, |c| db::confirm_proposed(c, id, &session))?;
    with_db(db, |c| db::add_event(c, id, "action", Some("accept")))?;
    Ok(session)
}

/// `harness queue add <file>`, run by a conversation: proposes the file's text as an item of the conversation's
/// project, found from `caller_pane`, and prints its number. Writes to the database without the app.
pub(crate) fn queue_add(args: &[String]) -> Result<i64, String> {
    let (conn, text) = queue_cli(args, "add")?;
    let (project, ..) = conversation(&conn)?;
    let id = db::add_proposed_queue_item(&conn, &project, &text)?;
    spawned_by_pane(&conn, id, "proposed")?;
    Ok(id)
}

/// Marks item `id` as spawned by the conversation or worker in this tmux pane (`caller_pane`), as `kind`.
fn spawned_by_pane(conn: &Connection, id: i64, kind: &str) -> Result<(), String> {
    let pane = caller_pane().unwrap_or_default();
    db::pane_item(conn, &pane)?.map_or(Ok(()), |parent| db::set_spawn(conn, id, parent, kind))
}

/// `harness queue cleanup <file>`, run by a conversation or a queue worker on Fable: adds the file's text to the
/// caller's project as a chore, without the user, marked as added by that caller, found from `caller_pane`. The app's
/// queue loop starts its triager.
pub(crate) fn queue_cleanup(args: &[String]) -> Result<i64, String> {
    let (conn, text) = queue_cli(args, "cleanup")?;
    let pane = caller_pane().ok_or("Not run by Harness: only a Harness conversation or queue worker can add a cleanup item.")?;
    let (project, model, first_line) = db::cleanup_caller(&conn, &pane)?
        .ok_or("This pane is not a Harness conversation or a queue worker at work: only those can add a cleanup item.")?;
    cleanup_allowed(model.as_deref())?;
    let id = db::add_cleanup_item(&conn, &project, &text, &first_line)?;
    spawned_by_pane(&conn, id, "cleanup")?;
    Ok(id)
}

/// Only a conversation or a queue worker Harness started on Fable may queue without the user; the model is the one Harness recorded at
/// its start, never one the caller names.
fn cleanup_allowed(model: Option<&str>) -> Result<(), String> {
    if model == Some("fable") {
        return Ok(());
    }
    Err("Only a conversation or queue worker running on Fable may add a cleanup item without the user. Propose it instead with \
`harness queue add <file>`: it waits in the queue until the user adds or discards it."
        .into())
}

/// The database and the trimmed text of `<file>`, for `harness queue <verb> <file>`.
fn queue_cli(args: &[String], verb: &str) -> Result<(Connection, String), String> {
    let [file] = args else { return Err(crate::usage(&format!("queue {verb}"))) };
    let text = std::fs::read_to_string(file).map_err(|e| format!("Could not read {file}: {e}"))?;
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("{file} is empty: write the item's text in it."));
    }
    if text.chars().count() > tools::MAX_TEXT {
        return Err(format!("{file} is longer than {} characters.", tools::MAX_TEXT));
    }
    Ok((app_db()?, text.to_string()))
}

/// `harness item tick <number> "<box text>"`: ticks the one matching box in queue item `<number>`'s brief file
/// (`tick_brief`). Works on the file and the database, without the app.
pub(crate) fn item_tick(args: &[String]) -> Result<(), String> {
    item_tick_in(std::env::var("HOME").ok().as_deref(), args)
}

/// `item_tick` with the home folder `home`, None when HOME is not set.
fn item_tick_in(home: Option<&str>, args: &[String]) -> Result<(), String> {
    let [number, text] = args else { return Err(crate::usage("item tick")) };
    let number = item_number(number)?;
    let home = home.ok_or("HOME is not set.")?;
    // queue.rs `brief_path`, under `data_dir` on macOS.
    let path = Path::new(home).join(format!("Library/Application Support/{}/queue-briefs/{number}.md", identifier()));
    tick_brief(&app_db_in(home)?, &path, number, text)
}

/// A queue item's number written as `12`, `#12` or `T12`.
fn item_number(word: &str) -> Result<i64, String> {
    word.trim_start_matches(['#', 'T', 't']).parse().map_err(|_| format!("{word} is not a queue item number."))
}

/// `harness message <number> "<text>"`, run from outside the app (a launchd or cron job, a script): leaves `<text>` for
/// conversation `<number>`, and the app's queue loop posts it there as if the user had typed it (queue.rs
/// `deliver_messages`). Works on the database, without the app.
pub(crate) fn message_cli(args: &[String]) -> Result<String, String> {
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
    if text.chars().count() > tools::MAX_TEXT {
        return Err(format!("The message is longer than {} characters.", tools::MAX_TEXT));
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
    db::add_pending_message(&conn, number, text, false)?;
    Ok(format!("Left the message for conversation {number}; Harness posts it there within a few seconds while it runs."))
}

/// `harness queue move <number> <project name or id>`: moves queue item `<number>` to the bottom of that project's
/// queue, to be triaged again there (`move_item`). Works on the database, without the app; its queue loop starts the
/// triager.
pub(crate) fn queue_move(args: &[String]) -> Result<String, String> {
    queue_move_in(std::env::var("HOME").ok().as_deref(), args)
}

/// `queue_move` with the home folder `home`, None when HOME is not set.
fn queue_move_in(home: Option<&str>, args: &[String]) -> Result<String, String> {
    let [number, project] = args else { return Err(crate::usage("queue move")) };
    let number = item_number(number)?;
    let conn = app_db_in(home.ok_or("HOME is not set.")?)?;
    let to = find_project(&db::list_projects(&conn, false)?, project)?.id.clone();
    let to = move_item(&conn, number, &to, None)?;
    Ok(format!("Moved item {number} to the bottom of {}'s queue; it is triaged again there.", to.name))
}

/// `harness queue projects`: the projects that are not archived, one a line (`project_lines`).
pub(crate) fn queue_projects(args: &[String]) -> Result<String, String> {
    queue_projects_in(std::env::var("HOME").ok().as_deref(), args)
}

/// `queue_projects` with the home folder `home`, None when HOME is not set.
fn queue_projects_in(home: Option<&str>, args: &[String]) -> Result<String, String> {
    if !args.is_empty() {
        return Err(crate::usage("queue projects"));
    }
    let conn = app_db_in(home.ok_or("HOME is not set.")?)?;
    Ok(project_lines(&db::list_projects(&conn, false)?))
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
    let line = |p: &db::Project| {
        let paths: Vec<&str> = p.project_contexts.iter().map(|f| f.path.as_str()).collect();
        format!("{}  {}  {}", p.id, p.name, paths.join(", ")).trim_end().to_string()
    };
    projects.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// Ticks the one box matching `text` in item `number`'s brief file at `path` (queue.rs `tick`), changing nothing else in
/// it, then moves the item's `updated_at`, so the brief open in the app shows the tick on its next poll.
fn tick_brief(conn: &Connection, path: &Path, number: i64, text: &str) -> Result<(), String> {
    let brief = std::fs::read_to_string(path).map_err(|e| format!("Could not read the ticket of item {number} at {}: {e}", path.display()))?;
    let ticked = queue::tick(&brief, text)?;
    std::fs::write(path, ticked).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    db::touch_queue_item(conn, number)
}

/// The app's database, opened from outside the app.
fn app_db() -> Result<Connection, String> {
    app_db_in(&std::env::var("HOME").map_err(|_| "HOME is not set.".to_string())?)
}

/// The app's database under home folder `home`.
fn app_db_in(home: &str) -> Result<Connection, String> {
    // `data_dir` on macOS.
    let path = Path::new(home).join(format!("Library/Application Support/{}/harness.db", identifier()));
    db::open_existing(&path).map_err(|e| format!("Could not open {}: {e}", path.display()))
}

/// `harness worktree`, run by a queue worker or by a conversation and its agents, found from `caller_pane`: a worker's
/// answer comes from `worker_worktree`; a conversation's from `conversation_worktree`.
pub(crate) fn worktree_cli(args: &[String]) -> Result<String, String> {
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

/// `harness worktree` for a queue worker: the working tree it holds (`kept_tree`); else a slot of the workers' pool
/// (queue.rs `take_slot_for`) with its branch checked out (queue.rs `worker_checkout`) and the uncommitted files
/// stashed when its last tree was taken put back (git.rs `pop_stash`), waiting for one as `wait_for_tree` does.
fn worker_worktree(conn: &Connection, item: &db::QueueItem) -> Result<String, String> {
    if let Some(tree) = kept_tree(item) {
        return Ok(format!("{tree}, yours throughout."));
    }
    let branch = item.branch.as_deref().ok_or("This queue item has no branch yet, so there is nothing to check out.")?;
    let cwd = std::env::current_dir().unwrap_or_default();
    let folder = item.pr_folder.clone().or_else(|| git::main_checkout(&cwd)).ok_or("Run it in the repository's folder: Harness cannot tell which repository this is.")?;
    let home = std::env::var("HOME").map_err(|_| "HOME is not set.".to_string())?;
    let slot = wait_for_tree(conn, item, "harness worktree", &|| {
        let size = queue::worker_pool_size(conn)?;
        let hooks = queue::SlotHooks {
            items: &|| db::all_queue_items(conn),
            hold: &|slot| db::set_worktree(conn, item.id, Some(slot)),
            took: &|id, slot| db::take_tree(conn, id, slot),
        };
        queue::take_slot_for(Path::new(&home), &folder, item, queue::worker_checkout(item, branch), size, false, false, &hooks)
    })?;
    let restored = match item.taken_tree.as_deref() {
        Some(taken) => git::pop_stash(&slot, &left_in(taken))?,
        None => false,
    };
    db::forget_taken_tree(conn, item.id)?;
    Ok(new_tree_answer(&slot, branch, restored))
}

/// Tries `take` every 5 seconds until it gets a working tree, recording on `item` why it waits, for 9 minutes: under
/// the 10 a Bash call may run; the caller runs `again` to keep its place in the line.
fn wait_for_tree(conn: &Connection, item: &db::QueueItem, again: &str, take: &dyn Fn() -> Result<git::Take, String>) -> Result<std::path::PathBuf, String> {
    wait_for_tree_every(conn, item, again, take, Duration::from_secs(9 * 60), Duration::from_secs(5))
}

/// `wait_for_tree`, trying every `pause` for `limit`.
fn wait_for_tree_every(conn: &Connection, item: &db::QueueItem, again: &str, take: &dyn Fn() -> Result<git::Take, String>, limit: Duration, pause: Duration) -> Result<std::path::PathBuf, String> {
    let until = std::time::Instant::now() + limit;
    loop {
        let reason = match take()? {
            git::Take::Got(slot) => return Ok(slot),
            git::Take::Wait(reason) => reason,
        };
        db::set_waiting(conn, item.id, Some(&reason))?;
        if std::time::Instant::now() >= until {
            db::pause_waiting(conn, item.id)?;
            return Err(format!("Still waiting for a working tree ({reason}). Run `{again}` again to keep waiting."));
        }
        std::thread::sleep(pause);
    }
}

/// The working tree a worker's `item` still holds: the one recorded on it, while its folder is there.
fn kept_tree(item: &db::QueueItem) -> Option<&str> {
    item.worktree.as_deref().filter(|w| Path::new(w).is_dir())
}

/// The words git.rs `clear_slot` puts in the message of a stash it made in the working tree `tree`.
fn left_in(tree: &str) -> String {
    format!("harness: left in {tree} on ")
}

/// What `harness worktree` tells a worker that got the new working tree `slot` with `branch` checked out; `restored`:
/// its uncommitted files were put back.
fn new_tree_answer(slot: &Path, branch: &str, restored: bool) -> String {
    let restored = if restored { "; your uncommitted files were restored" } else { "" };
    format!("{}, with {branch} checked out{restored}. Work only there.", slot.display())
}

/// `harness worktree <branch>`, run by a conversation or its agents in a repository's folder: takes a slot of the
/// conversations' pool (queue.rs `take_slot_for`) for that repository with `<branch>` checked out, made from the default
/// branch if it does not exist, records it on the conversation `item`, and returns its path. While none is free, or the
/// disk is too full, or an older conversation waits, it waits as `wait_for_tree` does.
// shortcut: a conversation holds one slot; a second `harness worktree` moves its hold to the new one, so the first can
// be taken while its agent still works there. Store several per item if conversations run parallel agents.
fn conversation_worktree(conn: &Connection, item: &db::QueueItem, branch: &str) -> Result<String, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    // The main checkout, also when run inside a linked working tree, so the pool is the repository's.
    let folder = git::main_checkout(&cwd).ok_or_else(|| format!("{} is not in a git repository.", cwd.display()))?;
    let home = std::env::var("HOME").map_err(|_| "HOME is not set.".to_string())?;
    let slot = wait_for_tree(conn, item, &format!("harness worktree {branch}"), &|| {
        let items = db::all_queue_items(conn)?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        if !queue::conversations_turn(&items, item.id, now) {
            return Ok(git::Take::Wait("another conversation has waited longer".to_string()));
        }
        let size = queue::conversation_pool_size(conn)?;
        let hooks = queue::SlotHooks {
            items: &|| db::all_queue_items(conn),
            hold: &|slot| db::set_worktree(conn, item.id, Some(slot)),
            took: &|id, slot| db::take_tree(conn, id, slot),
        };
        queue::take_slot_for(Path::new(&home), &folder, item, git::Checkout::Branch(branch), size, true, false, &hooks)
    })?;
    Ok(slot.display().to_string())
}

/// The tmux pane, or the `json:` handle of the agent without a terminal (agent.rs `start`), this command runs in.
fn caller_pane() -> Option<String> {
    std::env::var("HARNESS_PANE").or_else(|_| std::env::var("TMUX_PANE")).ok().filter(|p| !p.is_empty())
}

/// The conversation in this tmux pane (`caller_pane`): its project, model and first line.
fn conversation(conn: &Connection) -> Result<(String, Option<String>, String), String> {
    let pane = caller_pane().ok_or("Not run by Harness: only a Harness conversation can add a queue item.")?;
    db::talking_conversation(conn, &pane)?.ok_or_else(|| "This pane is not a Harness conversation: only a conversation can add a queue item.".into())
}

/// Runs the triager again on an item whose triager failed.
#[tauri::command]
pub(crate) async fn retry_queue_item(app: AppHandle, id: i64) -> Result<(), String> {
    write_then_triage(app, move |app| record_retry(&app.state::<Db>(), id).map(|session| (id, session)), spawn_triager).await
}

/// Moves failed item `id` back to Triaging with its "restart" event; returns its triager's session.
fn record_retry(db: &Db, id: i64) -> Result<String, String> {
    let session = uuid::Uuid::new_v4().to_string();
    with_db(db, |c| db::start_triage(c, id, &session, None))?;
    with_db(db, |c| db::add_event(c, id, "action", Some("restart")))?;
    Ok(session)
}

const CLARIFY: &str = crate::prompts::text(include_str!("../../../prompts/messages/clarify.md"));
const CLARIFY_AGAIN: &str = crate::prompts::text(include_str!("../../../prompts/messages/clarify-again.md"));
const BRIEF_WRONG: &str = crate::prompts::text(include_str!("../../../prompts/messages/brief-wrong.md"));

/// The conversation that resolves `clarify` item `id` with the user: the one already open, or a new Opus conversation
/// seeded with the item and the triager's questions, which it puts to the user; or, when a worker found its brief wrong,
/// with the brief and the report. It answers through the `answer_task_questions` tool.
#[tauri::command]
pub(crate) async fn open_clarify(app: AppHandle, id: i64) -> Result<db::QueueItem, String> {
    tauri::async_runtime::spawn_blocking(move || clarify_talk(&app, id, false)).await.map_err(|e| e.to_string())?
}

/// Starts the conversation for `clarify` item `id` in the background, as soon as the triager asked or a worker found
/// its brief wrong (`clarify_talk` with `asked`). If it cannot start, the item stays in Clarify with a note saying
/// why, and opening the item tries again.
pub(crate) fn start_clarify_talk(app: &AppHandle, id: i64) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = clarify_talk(&app, id, true) {
            eprintln!("queue: item {id}: {e}");
            let note = format!("The conversation about its questions could not start: {e}\n\nOpen the item to try again.");
            let _ = with_db(&app.state::<Db>(), |c| db::add_queue_note(c, id, &note));
        }
    });
}

/// One at a time, so the start after triage and the user opening the item cannot both start a conversation.
static CLARIFY_TALK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The open conversation about `clarify` item `id`'s questions, if any.
fn clarify_conversation(app: &AppHandle, id: i64) -> Result<Option<db::QueueItem>, String> {
    Ok(with_db(&app.state::<Db>(), db::all_queue_items)?
        .into_iter()
        .find(|i| i.state == "talking" && i.parent_id == Some(id) && i.spawn_kind.as_deref() == Some("clarify")))
}

/// The conversation about `clarify` item `id`: the open one, or a new one (`open_clarify`). `asked`: the triager has
/// just asked its questions, so an open conversation gets them as a message.
pub(crate) fn clarify_talk(app: &AppHandle, id: i64, asked: bool) -> Result<db::QueueItem, String> {
    let _one = CLARIFY_TALK.lock().unwrap_or_else(|e| e.into_inner());
    if app.try_state::<tools::Tools>().is_none() {
        return Err("The Harness tools are not running, so a conversation could not send the answers back. Restart Harness.".into());
    }
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    if item.state != "clarify" {
        return Err("This item has no open questions.".into());
    }
    let task = id.to_string();
    // As AskUserQuestion takes them: question, header, options and multiSelect.
    let questions = serde_json::to_string_pretty(&item.clarify).map_err(|e| e.to_string())?;
    if let Some(open) = clarify_conversation(app, id)? {
        // The triager asked again after this conversation sent the text back: it gets the new questions.
        if asked && !item.clarify.is_empty() {
            let pane = open.worker_pane.as_deref().ok_or("Its conversation is not running. End it, then open the item again.")?;
            let text = crate::prompts::fill(CLARIFY_AGAIN, &[("task", &task), ("text", &item.text), ("questions", &questions)]);
            tmux::send_auto(pane, &[], &text)?;
            with_db(&db, |c| db::add_event(c, open.id, "action", Some("message")))?;
            with_db(&db, |c| db::add_event(c, id, "action", Some("clarify")))?;
        }
        return Ok(open);
    }
    let text = match (&item.worker_report, item.clarify.is_empty()) {
        (Some(report), true) => {
            let brief = format!("Description: {}\n\n{}", item.description.as_deref().unwrap_or_default(), queue::brief(app, id).trim());
            crate::prompts::fill(BRIEF_WRONG, &[("task", &task), ("text", &item.text), ("brief", &brief), ("report", report)])
        }
        _ => crate::prompts::fill(CLARIFY, &[("task", &task), ("text", &item.text), ("questions", &questions)]),
    };
    let talk = queue::start_conversation(app, &item.project_id, &text, &item.images, Some("opus"), None)?;
    with_db(&db, |c| db::set_spawn(c, talk.id, id, "clarify"))?;
    with_db(&db, |c| db::add_event(c, id, "action", Some("clarify")))?;
    with_db(&db, |c| db::queue_item(c, talk.id))
}

/// Replaces `clarify` item `id`'s text with `text`, which answers its questions, keeps the old text in its history,
/// ends the conversation that settled it, and starts its triager again.
#[tauri::command]
pub(crate) async fn answer_clarify(app: AppHandle, id: i64, text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let text = text.trim();
        if text.is_empty() {
            return Err("Write the task's new text.".to_string());
        }
        let db = app.state::<Db>();
        let old = with_db(&db, |c| db::queue_item(c, id))?.text;
        let session = uuid::Uuid::new_v4().to_string();
        if !with_db(&db, |c| db::answer_clarify(c, id, text, &session))? {
            return Err(format!("Task {id} has no open questions."));
        }
        with_db(&db, |c| db::add_queue_note(c, id, &format!("Text before the answers to its questions:\n\n{old}")))?;
        with_db(&db, |c| db::add_event(c, id, "action", Some("answered")))?;
        // The user chose to create the ticket and close: the conversation that settled it ends.
        if let Some(talk) = clarify_conversation(&app, id)? {
            crate::commands::terminals::end_conversation(&app, &talk)?;
        }
        start_triager(&app, id, &session)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Replaces the text of item `id`, which no worker has taken, with `text`, and keeps the old text in its history. A
/// clarify item is answered (`answer_clarify`); a queued or held one is triaged again, as its brief came from the old
/// text (`db::edit_queue_text`); a proposed one has no brief yet and only takes the new text.
#[tauri::command]
pub(crate) async fn edit_queue_text(app: AppHandle, id: i64, text: String) -> Result<(), String> {
    let old = with_db(&app.state::<Db>(), |c| db::queue_item(c, id))?;
    if old.state == "clarify" {
        return answer_clarify(app, id, text).await;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let text = text.trim();
        if text.is_empty() {
            return Err("Write the task's new text.".to_string());
        }
        let db = app.state::<Db>();
        let session = uuid::Uuid::new_v4().to_string();
        if !with_db(&db, |c| db::edit_queue_text(c, id, text, &session))? {
            return Err(format!("Task {id} has been taken by a worker, so its text can't change. Add a note instead."));
        }
        with_db(&db, |c| db::add_queue_note(c, id, &format!("Text before it was edited:\n\n{}", old.text)))?;
        with_db(&db, |c| db::add_event(c, id, "action", Some("edited")))?;
        if with_db(&db, |c| db::queue_item(c, id))?.state == "triaging" {
            return start_triager(&app, id, &session);
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Starts the worker again on an item whose worker failed or was ended, without a new brief.
#[tauri::command(async)]
pub(crate) fn retry_work(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::retry_work(c, id))?;
    with_db(&db, |c| db::add_event(c, id, "action", Some("restart")))?;
    queue::nudge();
    Ok(())
}

/// Sends a held item back to its triager with the user's note and the current brief, and keeps the note in its history.
/// The new brief puts the item at the bottom of the queue (db::finish_triage).
#[tauri::command]
pub(crate) async fn revise_queue_item(app: AppHandle, id: i64, note: String) -> Result<(), String> {
    write_then_triage(app, move |app| record_request_changes(&app.state::<Db>(), id, &note).map(|session| (id, session)), spawn_triager).await
}

/// Moves held item `id` back to Triaging with the user's `note`, kept in its history, and a "message" event; returns
/// its triager's session.
fn record_request_changes(db: &Db, id: i64, note: &str) -> Result<String, String> {
    let note = note.trim();
    if note.is_empty() {
        return Err("Write what to change.".to_string());
    }
    let session = uuid::Uuid::new_v4().to_string();
    with_db(db, |c| db::start_triage(c, id, &session, Some(note)))?;
    with_db(db, |c| db::add_queue_note(c, id, &format!("Requested changes:\n\n{note}")))?;
    with_db(db, |c| db::add_event(c, id, "action", Some("message")))?;
    Ok(session)
}

/// Puts a queued item on hold while the user writes what to change.
#[tauri::command(async)]
pub(crate) fn hold_queue_item(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::set_queue_state(c, id, "hold"))
}

/// Moves a queued or held item to the bottom of another project's queue and starts its triager there, as its brief was
/// written for the old project. Starting the triager nudges the queue, so the old project may start its next item.
#[tauri::command]
pub(crate) async fn move_queue_item_to_project(app: AppHandle, id: i64, project: String) -> Result<(), String> {
    write_then_triage(app, move |app| record_move(&app.state::<Db>(), id, &project).map(|session| (id, session)), spawn_triager).await
}

/// Moves item `id` to `project` and back to Triaging (`move_item`); returns its triager's session.
fn record_move(db: &Db, id: i64, project: &str) -> Result<String, String> {
    let session = uuid::Uuid::new_v4().to_string();
    with_db(db, |c| move_item(c, id, project, Some(&session)))?;
    Ok(session)
}

/// Moves queued or held item `id` to the bottom of project `project`'s queue and back to Triaging under
/// `triager_session_id`, and returns that project; with no session, the app's queue loop starts its triager
/// (`db::untriaged`). Refused when the project does not exist, the item is in it already, or the item is not queued or
/// held (`refuse_move`). The one path every move takes: the Move menu, the chat tool `move_task` (tools.rs), a triager's
/// `move_to` (queue.rs `record_triage_move`) and `harness queue move`.
pub(crate) fn move_item(c: &Connection, id: i64, project: &str, triager_session_id: Option<&str>) -> Result<db::Project, String> {
    let to = db::list_projects(c, true)?.into_iter().find(|p| p.id == project).ok_or(format!("No project with id {project}."))?;
    let item = db::queue_item(c, id).map_err(|_| format!("There is no queue item {id}."))?;
    refuse_move(id, &item.state, &item.project_id, &to)?;
    db::move_queue_item_to_project(c, id, &to.id, triager_session_id)?;
    Ok(to)
}

/// Refuses to move item `id`, in `state` and in project `from`, to `to` when it is there already or is not queued or
/// held: a worker has it, or it is a conversation.
pub(crate) fn refuse_move(id: i64, state: &str, from: &str, to: &db::Project) -> Result<(), String> {
    if from == to.id {
        return Err(format!("Item {id} is already in {}.", to.name));
    }
    if !matches!(state, "queued" | "hold") {
        return Err(format!("Item {id} is {state}: only a queued or held item can be moved."));
    }
    Ok(())
}

/// Returns an item on hold to the queue, in the same place.
#[tauri::command(async)]
pub(crate) fn unhold_queue_item(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::set_queue_state(c, id, "queued"))?;
    queue::nudge();
    Ok(())
}

/// "Do it now": starts a queued or held item's worker at once, past its project's pause, the agent limit and the
/// project order (queue::force_start). Returns once the item is queued; the worker starts in the background.
#[tauri::command(async)]
pub(crate) fn start_queue_item_now(app: AppHandle, id: i64) -> Result<(), String> {
    // A held item goes back to the queue first: `db::start_work` takes only queued items.
    with_db(&app.state::<Db>(), |c| db::set_queue_state(c, id, "queued"))?;
    queue::force_start(&app, id);
    Ok(())
}

/// Marks an item to start overnight (queue.rs `to_start`), or clears the mark.
#[tauri::command(async)]
pub(crate) fn set_queue_item_overnight(db: State<Db>, id: i64, on: bool) -> Result<(), String> {
    with_db(&db, |c| {
        db::set_queue_overnight(c, id, on)?;
        // A stopped item never starts overnight, so marking it puts it back in the queue.
        if on { db::retry_work(c, id)?; }
        Ok(())
    })?;
    queue::nudge();
    Ok(())
}

/// Adds an item at the front of a project's queue for pull request `number` in folder `cwd`: `kind` `checks` fixes its
/// failed checks, `conflict` resolves its conflicts, `change` makes the change `note` asks for, `deklonk` runs
/// `/harness:deklonk` on it; `manual` for the Deklonk button (queue.rs `add_finishing`). Returns `added`, `started` or `skipped`.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn add_finishing_item(app: AppHandle, cwd: String, kind: String, number: i64, title: String, branch: String, note: String, manual: Option<bool>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let done = queue::add_finishing(&app, &cwd, &kind, number, &title, &branch, &note, manual.unwrap_or(false))?;
        // A requested change, a checks fix or a conflict fix touches the item that opened the pull request.
        pr_action(&app, &cwd, number, if kind == "change" { "request change" } else { &kind });
        Ok(done.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Discards an item: archives it as deleted, closing its worker if it has one. The name stays for older phone clients.
#[tauri::command(async)]
pub(crate) fn delete_queue_item(app: AppHandle, id: i64) -> Result<(), String> {
    end_item(&app, id, true, "discard")
}

/// Archives an item in any state, closing its worker if it has one; with `close_pr`, closes its open pull request first.
/// Archived, it holds no working tree, and the pool takes the tree back.
#[tauri::command]
pub(crate) async fn archive_item(app: AppHandle, id: i64, close_pr: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let item = with_db(&app.state::<Db>(), |c| db::queue_item(c, id))?;
        if let (true, Some(n), Some(folder)) = (close_pr, item.pr_number, item.pr_folder.as_deref()) {
            let n = n.to_string();
            let state = git::run("gh", Path::new(folder), &["pr", "view", &n, "--json", "state", "--jq", ".state"])?;
            if state.trim() == "OPEN" {
                git::run("gh", Path::new(folder), &["pr", "close", &n])?;
            }
        }
        end_item(&app, id, false, "archive")
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Moves an item waiting on its checks out of them, by the user's say: `done` archives it, `failed` sets it to Work
/// failed, `queued` puts it back in the queue in the same place for a new worker. Its worker is closed if it still runs,
/// and its working tree is given back to the pool.
#[tauri::command]
pub(crate) async fn leave_checks(app: AppHandle, id: i64, to: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<Db>();
        let item = with_db(&db, |c| db::queue_item(c, id))?;
        if item.state != "checks" {
            return Err(format!("Task {id} is {}: only a task waiting on its checks can be moved out of them.", item.state));
        }
        let state = match to.as_str() {
            "done" => return end_item(&app, id, false, "archive"),
            "failed" => "work_failed",
            "queued" => "queued",
            _ => return Err(format!("A task waiting on its checks can be set to done, failed or queued, not {to}.")),
        };
        if !with_db(&db, |c| db::leave_checks_by_hand(c, id, state))? {
            return Err(format!("Task {id} is no longer waiting on its checks."));
        }
        with_db(&db, |c| db::add_event(c, id, "action", Some(if state == "queued" { "requeue" } else { "fail" })))?;
        if let Some(p) = &item.worker_pane {
            let _ = tmux::kill_pane(p);
            queue::record_usage(&app, &item);
        }
        queue::remove_worker_files(&app, id);
        queue::give_back_slot(&app, &item)?;
        queue::nudge();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Archives item `id` (`deleted`: discarded), recording `action`, and closes its worker.
fn end_item(app: &AppHandle, id: i64, deleted: bool, action: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    with_db(&db, |c| db::add_event(c, id, "action", Some(action)))?;
    with_db(&db, |c| db::archive_queue_item(c, id, deleted))?;
    if let Some(p) = &item.worker_pane {
        let _ = tmux::kill_pane(p);
        queue::record_usage(app, &item);
    }
    queue::remove_worker_files(app, id);
    queue::remove_brief(app, id);
    queue::nudge();
    Ok(())
}

/// The brief's files and approach, in markdown.
#[tauri::command(async)]
pub(crate) fn queue_brief(app: AppHandle, id: i64) -> String {
    queue::brief(&app, id)
}

/// The item's notes and renames, oldest first (db::queue_history).
#[tauri::command(async)]
pub(crate) fn queue_history(db: State<Db>, id: i64) -> Result<Vec<db::HistoryEntry>, String> {
    with_db(&db, |c| db::queue_history(c, id))
}

/// Sets the item's title and records the old one in its history.
#[tauri::command(async)]
pub(crate) fn rename_queue_item(db: State<Db>, id: i64, name: String) -> Result<(), String> {
    with_db(&db, |c| db::rename_queue_item(c, id, &name))
}

/// Adds a note to the item's history.
#[tauri::command(async)]
pub(crate) fn add_queue_note(db: State<Db>, id: i64, text: String) -> Result<(), String> {
    with_db(&db, |c| db::add_queue_note(c, id, &text))
}

/// One of an item's images, as a `data:` URL.
#[tauri::command(async)]
pub(crate) fn queue_image(app: AppHandle, path: String) -> Result<String, String> {
    if !attachments::is_saved(&app, &path) {
        return Err("This image is no longer on the Mac.".into());
    }
    git::data_url(&std::fs::read(&path).map_err(|e| e.to_string())?)
}

/// Moves an item before `before`, or to the bottom when None.
#[tauri::command(async)]
pub(crate) fn move_queue_item(db: State<Db>, id: i64, before: Option<i64>) -> Result<(), String> {
    with_db(&db, |c| db::move_queue_item(c, id, before))?;
    queue::nudge();
    Ok(())
}

/// Pauses a queue item so it does not start (queue.rs `to_start`), or resumes it.
#[tauri::command(async)]
pub(crate) fn set_queue_item_paused(db: State<Db>, id: i64, on: bool) -> Result<(), String> {
    with_db(&db, |c| db::set_queue_paused(c, id, on))?;
    queue::nudge();
    Ok(())
}

/// Ends a queue item's hold and its wait after its brief, so it starts as soon as a place is free (queue::start_now).
#[tauri::command(async)]
pub(crate) fn start_queue_item(app: AppHandle, id: i64) -> Result<(), String> {
    queue::start_now(&app, id)
}

/// Changes an item's `model` (one of tmux::MODELS), `size` (one of queue::SIZES) or `persona` (a persona's name, or empty for none).
#[tauri::command(async)]
pub(crate) fn set_queue_item(db: State<Db>, id: i64, field: String, value: String) -> Result<(), String> {
    with_db(&db, |c| {
        let known = match field.as_str() {
            "model" => tmux::MODELS.contains(&value.as_str()),
            "size" => queue::SIZES.contains(&value.as_str()),
            _ => value.is_empty() || personas::for_work(&personas::load(c)?.personas).any(|p| p.name == value),
        };
        if !known {
            return Err(format!("There is no {field} named {value}."));
        }
        db::set_queue_choice(c, id, &field, &value)?;
        // A worker running without a terminal changes model now; one in a terminal keeps it until its next start.
        if field == "model" && !value.is_empty() {
            if let Some(pane) = db::queue_item(c, id)?.worker_pane.filter(|p| agent::is_json(p) && agent::alive(p)) {
                let _ = agent::set_model(&pane, &value);
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests;
