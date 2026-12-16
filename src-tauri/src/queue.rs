//! A project's queue of work. Each item is the user's text and images plus a brief, which a triager writes: a short
//! `claude -p` run in the project's main folder that reads a little of the code and returns the brief as structured
//! output. Its opening (system prompt, tools, schema) is the same on every run so the prompt cache holds; all that
//! varies goes in the message, on stdin.
//!
//! Queued items then start as workers (`watch`): one `claude` per item in a tmux session of its own, up to the
//! "Agents in parallel" setting, taking projects in the order of the left-hand list (`to_start`). A worker reports by
//! writing a file whose first line is `done`, `failed` or `brief wrong`; Harness reads it, closes the worker, and
//! either removes the item (its pull request is open), puts it in Clarify with a conversation open on it (`brief wrong`),
//! or sends it back to the triager with the report.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::db::{self, QueueItem};
use crate::commands::settings::data_dir;
use crate::{accounts, home, personas, prompts, sessions, tmux, with_db, workspace, Db};

pub const SIZES: &[&str] = &["paper cut", "small", "large", "x-large"];
pub const CATEGORIES: &[&str] = &["bug", "feature", "chore"];
/// How much of the triager's newest step a row shows.
const STEP_CHARS: usize = 60;

/// The address a queue item's number is linked to, followed by its id; App.tsx `openTerminalLink` opens the item on a
/// click. It stays http(s) because the terminal drops links in other schemes.
pub(crate) const QUEUE_LINK: &str = "https://harness.invalid/queue/";

/// The rule every queue worker and conversation gets: queue item numbers are links that open the item in Harness.
fn queue_link_rules() -> String {
    prompts::fill(prompts::text(include_str!("../../prompts/queue-links.md")), &[("queue", QUEUE_LINK)])
}

/// Every worker's instructions after the project's own; the same on every start, so the prompt cache holds.
const WORKER_RULES: &str = prompts::text(include_str!("../../prompts/worker.md"));

/// Where an item Harness adds for a pull request's failed checks or conflicts goes in its project's queue (in position
/// order, each item's position and whether it is such an item): below the run of them at the top, above everything
/// else.
fn front_position(items: &[(i64, bool)]) -> i64 {
    items.iter().find(|(_, front)| !front).or(items.last()).map_or(1, |&(p, front)| if front { p + 1 } else { p })
}

/// The briefs Harness writes itself, for follow-up work on a pull request (`add_finishing`).
const DETACHED: &str = prompts::text(include_str!("../../prompts/briefs/detached.md"));
const CHECKS: &str = prompts::text(include_str!("../../prompts/briefs/checks.md"));
const CONFLICT: &str = prompts::text(include_str!("../../prompts/briefs/conflict.md"));
const CONFLICTS: &str = prompts::text(include_str!("../../prompts/briefs/conflicts.md"));
const CONFLICT_MERGE: &str = prompts::text(include_str!("../../prompts/briefs/conflict-merge.md"));
const CHANGE: &str = prompts::text(include_str!("../../prompts/briefs/change.md"));
const CHANGE_SAME_PR: &str = prompts::text(include_str!("../../prompts/briefs/change-same-pr.md"));
const DEKLONK: &str = prompts::text(include_str!("../../prompts/briefs/deklonk.md"));

/// What a worker on an open pull request's branch is told of the working tree Harness took for it: detached, because git
/// checks a branch out in only one tree and another tree (the user's, running the app) may have it.
fn detached(branch: &str) -> String {
    prompts::fill(DETACHED, &[("branch", branch)])
}

/// What the item's worker does to fix the failed checks `failing` on pull request `number`.
fn checks_brief(number: i64, title: &str, branch: &str, failing: &str) -> String {
    prompts::fill(CHECKS, &[("number", &number.to_string()), ("title", title), ("branch", branch), ("failing", failing), ("detached", &detached(branch))])
}

/// What a `conflict` item's worker does to resolve the conflicts of the pull requests `prs` with their base branches
/// (each one's `note`, when known), one after another, each in its own working tree (`worktree`) or, with none, in the
/// worker's, which has the first such one's branch checked out detached. One pull request with no tree of its own gets
/// a one-line brief: the worker's message names its branch and tree. Each brief has the worker merge each pull request
/// once its checks pass, before the next, except one that waits for the user.
fn conflict_brief(prs: &[db::MergedPr]) -> String {
    if let [pr] = prs {
        if pr.worktree.is_none() {
            return prompts::fill(CONFLICT, &[("number", &pr.number.to_string()), ("waits", waits(pr)), ("merge", CONFLICT_MERGE)]);
        }
    }
    let list: String = prs
        .iter()
        .map(|pr| {
            let tree = pr.worktree.as_ref().map_or("your working tree".to_string(), |w| format!("its own working tree `{w}`"));
            let base = if pr.note.is_empty() { String::new() } else { format!(", base branch `{}`", pr.note) };
            format!("- #{} ({}): branch `{}`{base}, in {tree}{}\n", pr.number, pr.title, pr.branch, waits(pr))
        })
        .collect();
    let number = prs.first().map_or(String::new(), |pr| pr.number.to_string());
    let shared = prs.iter().find(|pr| pr.worktree.is_none()).map_or(String::new(), |pr| detached(&pr.branch));
    prompts::fill(CONFLICTS, &[("list", &list), ("number", &number), ("detached", &shared), ("merge", CONFLICT_MERGE)])
}

/// What follows conflict pull request `pr` where a brief or message names it: that it is not to be merged, when its item
/// waits for the user; else nothing.
fn waits(pr: &db::MergedPr) -> &'static str {
    if pr.waits_for_user { "; it waits for the user: do not merge it" } else { "" }
}

/// What the item's worker does to make the change `instruction` on pull request `number`: it goes on the same pull request.
fn change_brief(number: i64, title: &str, branch: &str, instruction: &str) -> String {
    let number = number.to_string();
    let how = prompts::fill(CHANGE_SAME_PR, &[("number", &number), ("branch", branch)]);
    prompts::fill(CHANGE, &[("number", &number), ("title", title), ("instruction", instruction), ("detached", &detached(branch)), ("how", &how)])
}

/// What the item's worker does to run `/harness:deklonk` on the files pull request `number` changed, in a pull request
/// into its branch `branch` (the Deklonk button adds it).
fn deklonk_brief(number: i64, title: &str, branch: &str) -> String {
    prompts::fill(DEKLONK, &[("number", &number.to_string()), ("title", title), ("branch", branch), ("detached", &detached(branch))])
}

/// Adds an item at the front of the queue of the project with folder `folder`, for pull request `number` there (a
/// `change` goes through triage there first, which holds back the items below it: see `to_start`):
/// `kind` is `checks` (fix its failed checks, `note` naming them), `conflict` (resolve its conflicts), `change` (make the
/// change `note` asks for), `deklonk` (run `/harness:deklonk` on it, in a pull request into its branch; one per pull
/// request ever, archived or not). `merged` is refused: Harness cleans up after a merge itself. Nothing is added when the folder is no
/// project's, when an item for the same pull request and event exists, or, for checks, when any item has the pull
/// request or its branch (a worker kept for it gets a checks failure from `check_pr`). Every `change` is added. A
/// conflict item that exists already and has no worker is started at once instead, whatever the project's pause.
/// A repository has one conflict item: a new conflict joins the one queued or running there (`join_conflict`). A
/// conflict also finds the rest: every other open pull request of the user's that conflicts joins the same item.
/// `manual`: a deklonk the user asked for with the Deklonk button, which skips the triager and starts its worker at once,
/// whatever the project's pause and the "Agents in parallel" limit.
/// Returns `added`, `started` or `skipped`, for pull request `number`.
#[allow(clippy::too_many_arguments)]
pub fn add_finishing(app: &AppHandle, folder: &str, kind: &str, number: i64, title: &str, branch: &str, note: &str, manual: bool) -> Result<&'static str, String> {
    // Read before the first add, which wakes the queue, so the rest join before its worker can start. A few seconds old
    // will do: the conflicts a merge finds come in one after another, right after `update_open` read them.
    let rest = if kind == "conflict" { crate::git::conflicting_open(Path::new(folder), Duration::from_secs(10)) } else { Vec::new() };
    let s = |pr: &Value, k: &str| pr[k].as_str().unwrap_or_default().to_string();
    // The Resolve conflicts button sends no base branch; the list has it.
    let base = rest.iter().find(|pr| pr["number"].as_i64() == Some(number)).map(|pr| s(pr, "baseRefName")).filter(|b| note.is_empty() && !b.is_empty());
    let done = add_one(app, folder, kind, number, title, branch, base.as_deref().unwrap_or(note), true, manual)?;
    for pr in &rest {
        match pr["number"].as_i64() {
            Some(n) if n != number => {
                add_one(app, folder, kind, n, &s(pr, "title"), &s(pr, "headRefName"), &s(pr, "baseRefName"), false, false)?;
            }
            _ => {}
        }
    }
    Ok(done)
}

/// `add_finishing` for the one pull request `number`; a conflict item that has it already is started only when `start`.
#[allow(clippy::too_many_arguments)]
fn add_one(app: &AppHandle, folder: &str, kind: &str, number: i64, title: &str, branch: &str, note: &str, start: bool, manual: bool) -> Result<&'static str, String> {
    let db = app.state::<Db>();
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let Some(project) = projects.iter().find(|p| p.project_contexts.iter().any(|f| f.path == folder)) else { return Ok("skipped") };
    // The working tree is a slot taken when the worker starts (`start_worker`).
    let pr = db::MergedPr { number, title: title.to_string(), branch: branch.to_string(), note: note.to_string(), into_branch: None, worktree: None, waits_for_user: false };
    let pr = if kind == "conflict" { conflict_pr(app, &project.id, folder, pr)? } else { pr };
    let (text, md, model) = match kind {
        "conflict" => (
            CONFLICT_TITLE.to_string(),
            conflict_brief(std::slice::from_ref(&pr)),
            // Opus, not sonnet: a conflict is resolved by reading what both sides meant.
            "opus",
        ),
        // Opus, not sonnet: the cause of a failed check is not known yet.
        "checks" => (format!("Fix the failed checks of pull request #{number}: {title}"), checks_brief(number, title, branch, note), "opus"),
        "change" => {
            (format!("Pull request #{number}: {note}"), change_brief(number, title, branch, note), "opus")
        }
        "deklonk" => (format!("Run /harness:deklonk on pull request #{number}: {title}"), deklonk_brief(number, title, branch), "opus"),
        _ => return Err(format!("No item is added for {kind}.")),
    };
    // Only a conflict item lists its pull requests apart from its title; the others describe themselves in their text.
    let description = if kind == "conflict" { prs_description(std::slice::from_ref(&pr)) } else { text.clone() };
    // A change is follow-up work in the user's words, and a deklonk item needs a model picked for the code it cleans, so a
    // triager briefs them, starting from Harness's brief; checks and conflict items follow fixed steps and are queued as written.
    // A deklonk the user asked for runs Harness's brief on Opus as written.
    let triager = (matches!(kind, "change" | "deklonk") && !manual).then(|| uuid::Uuid::new_v4().to_string());
    let added = with_db(&db, |c| {
        let items = db::queue_items(c, &project.id)?;
        let taken = taken_by(&items, kind, folder, number, branch);
        if let Some(i) = taken.filter(|i| start && kind == "conflict" && i.state == "queued" && i.worker_pane.is_none()) {
            return Ok(Err(i.id));
        }
        // Its item reports with its own pull request's number, so it no longer covers this one: found by its parent.
        let deklonked = || -> Result<bool, String> {
            Ok(match db::item_for_pr(c, folder, number)? {
                Some(ticket) => db::deklonk_of(c, ticket)?.is_some(),
                None => false,
            })
        };
        if taken.is_some() || kind == "deklonk" && deklonked()? {
            return Ok(Ok(None));
        }
        if kind == "conflict" {
            if let Some(joined) = join_conflict(c, &items, folder, &pr)? {
                return Ok(Ok(Some(joined)));
            }
        }
        let at = front_position(&items.iter().map(|i| (i.position, i.kind.is_some())).collect::<Vec<_>>());
        let item = db::NewFinishing {
            project: &project.id,
            position: at,
            kind,
            text: &text,
            description: &description,
            model,
            branch: Some(branch),
            worktree: None,
            number,
            folder,
            triager: triager.as_deref(),
            // A deklonk item keeps the pull request it cleans, which waits for it (`busy_branches`): its own branch and
            // number become its pull request's once it opens one.
            merged: matches!(kind, "conflict" | "deklonk").then_some(&pr),
        };
        db::add_finishing_item(c, &item).map(|id| Ok(Some((id, md.clone()))))
    })?;
    // Outside `with_db`: `force_start` takes its own locks.
    let added = match added {
        Err(id) => {
            force_start(app, id);
            return Ok("started");
        }
        Ok(added) => added,
    };
    let Some((id, md)) = added else { return Ok("skipped") };
    let dir = brief_dir(app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not save the ticket: {e}"))?;
    std::fs::write(brief_path(app, id)?, md).map_err(|e| format!("Could not save the ticket: {e}"))?;
    match &triager {
        Some(session) => crate::commands::queue::start_triager(app, id, session)?,
        None if manual => {
            force_start(app, id);
            return Ok("started");
        }
        None => nudge(),
    }
    Ok("added")
}

/// The item that keeps `add_finishing` from adding a `kind` item for pull request `number` in `folder`: one of the same
/// kind for it, or, for checks, any item with the pull request or its branch `branch`. None for a `change`. A conflict
/// is taken only by a conflict item that can still act on it (`acts`): one that finished, or waits on its checks or in
/// review with no worker, is passed over, and a new item is added.
fn taken_by<'a>(items: &'a [QueueItem], kind: &str, folder: &str, number: i64, branch: &str) -> Option<&'a QueueItem> {
    if kind == "change" {
        return None;
    }
    let same_pr = |i: &&QueueItem| covers(i, folder, number);
    items.iter().filter(same_pr).find(|i| i.kind.as_deref() == Some(kind) && (kind != "conflict" || acts(i)) || kind == "checks")
        .or_else(|| items.iter().find(|i| kind == "checks" && i.branch.as_deref() == Some(branch)))
}

/// Whether item `i` can still act on its pull requests: it has not started yet, or a worker is running on it.
fn acts(i: &QueueItem) -> bool {
    match i.state.as_str() {
        "queued" | "triaging" | "hold" | "clarify" => true,
        "working" | "checks" | "review" | "talking" => i.worker_pane.is_some(),
        _ => false,
    }
}

/// One `conflict` item per repository: a conflicting pull request joins the one in `folder` whose worker is running
/// (`acts`), else the queued one whose worker has not started.
fn open_conflict<'a>(items: &'a [QueueItem], folder: &str) -> Option<&'a QueueItem> {
    let conflicts = || items.iter().filter(|i| i.kind.as_deref() == Some("conflict") && i.pr_folder.as_deref() == Some(folder) && !i.merged_prs.is_empty());
    conflicts()
        .find(|i| i.worker_pane.is_some() && acts(i) && i.state != "queued")
        .or_else(|| conflicts().find(|i| i.state == "queued" && i.worker_pane.is_none()))
}

/// Pull request `pr` joins the conflict item of `folder` among `items` (`open_conflict`): its description and pull
/// requests list it. A running worker is told about it, and goes back to work if it had reported done. Returns the item's id
/// and its new brief; None when there is no such item, or its worker started or closed in between, and the pull
/// request gets an item of its own.
fn join_conflict(c: &rusqlite::Connection, items: &[QueueItem], folder: &str, pr: &db::MergedPr) -> Result<Option<(i64, String)>, String> {
    let Some(item) = open_conflict(items, folder) else { return Ok(None) };
    let prs = [item.merged_prs.as_slice(), std::slice::from_ref(pr)].concat();
    let description = prs_description(&prs);
    if item.worker_pane.is_none() {
        return Ok(db::update_merged_item(c, item.id, CONFLICT_TITLE, &description, &prs)?.then(|| (item.id, conflict_brief(&prs))));
    }
    if !db::update_started_merged_item(c, item.id, CONFLICT_TITLE, &description, &prs)? {
        return Ok(None);
    }
    db::add_pending_message(c, item.id, &conflict_joined(pr, item.pr_number.unwrap_or(pr.number)), true)?;
    Ok(Some((item.id, conflict_brief(&prs))))
}

/// Conflicting pull request `pr` in `folder` of project `project`, with what its worker needs to know: its working tree
/// when it joins a running worker (`joining_tree`), and whether the item that opened it waits for the user to merge.
fn conflict_pr(app: &AppHandle, project: &str, folder: &str, pr: db::MergedPr) -> Result<db::MergedPr, String> {
    let waits_for_user = with_db(&app.state::<Db>(), |c| db::pr_waits_for_user(c, folder, pr.number))?;
    Ok(db::MergedPr { worktree: joining_tree(app, project, folder, &pr)?, waits_for_user, ..pr })
}

/// The working tree of pull request `pr` (`pr_tree`) when it is to join the conflict item in `folder` of project
/// `project` whose worker is running, which is past `own_trees`; None otherwise: a queued item finds its trees when it
/// starts.
fn joining_tree(app: &AppHandle, project: &str, folder: &str, pr: &db::MergedPr) -> Result<Option<String>, String> {
    let items = with_db(&app.state::<Db>(), |c| db::queue_items(c, project))?;
    match open_conflict(&items, folder) {
        Some(item) if item.worker_pane.is_some() => pr_tree(app, folder, pr, item.id),
        _ => Ok(None),
    }
}

const CONFLICT_JOINED: &str = prompts::text(include_str!("../../prompts/messages/conflict-joined.md"));

/// The message telling a conflict item's running worker that pull request `pr` joined its item, which reports with
/// pull request `first`.
fn conflict_joined(pr: &db::MergedPr, first: i64) -> String {
    let tree = match &pr.worktree {
        Some(w) => format!("in its own working tree `{w}`"),
        None => format!("with no working tree of its own: resolve it in your working tree, after `git checkout --detach origin/{}`", pr.branch),
    };
    let base = if pr.note.is_empty() { String::new() } else { format!(", base branch `{}`", pr.note) };
    let number = pr.number.to_string();
    let first = first.to_string();
    prompts::fill(CONFLICT_JOINED, &[("number", &number), ("title", &pr.title), ("branch", &pr.branch), ("base", &base), ("tree", &tree), ("waits", waits(pr)), ("first", &first)])
}

/// The title of every `conflict` item, whatever pull requests it covers.
const CONFLICT_TITLE: &str = "Resolve conflicts";

/// The description of a `conflict` item resolving the conflicts of `prs`: their numbers and titles on one line.
fn prs_description(prs: &[db::MergedPr]) -> String {
    match prs {
        [pr] => format!("Pull request #{}: {}", pr.number, pr.title),
        _ => format!(
            "Pull requests {}: {}",
            prs.iter().map(|p| format!("#{}", p.number)).collect::<Vec<_>>().join(", "),
            prs.iter().map(|p| p.title.as_str()).collect::<Vec<_>>().join("; ")
        ),
    }
}

/// Whether item `i` is about pull request `number` in `folder`: its own, or one of those a combined clean-up covers.
fn covers(i: &QueueItem, folder: &str, number: i64) -> bool {
    i.pr_folder.as_deref() == Some(folder) && (i.pr_number == Some(number) || i.merged_prs.iter().any(|p| p.number == number))
}

/// The project's main folder: its first folder, else its own folder under the home folder.
fn main_folder(app: &AppHandle, project: &db::Project) -> Result<String, String> {
    match project.project_contexts.first() {
        Some(f) => Ok(f.path.clone()),
        None => Ok(workspace::ensure(&home(app)?, &project.id)?.to_string_lossy().into_owned()),
    }
}

/// Where the project's triagers start: the main folder's triage copy (`git::triage_copy`), brought up to GitHub's
/// default branch first when `update`, so they read the code as merged, whatever branch or edits the main checkout
/// has; the main folder when there is no copy. A failed update leaves the copy as it was.
fn triage_folder(app: &AppHandle, project: &db::Project, update: bool) -> Result<String, String> {
    let (home, main) = (home(app)?, main_folder(app, project)?);
    if update {
        if let Err(e) = crate::git::update_triage_copy(&home, Path::new(&main)) {
            eprintln!("triage copy of {main}: {e}");
        }
    }
    let copy = crate::git::triage_copy(&home, Path::new(&main));
    Ok(if copy.join(".git").exists() { copy.to_string_lossy().into_owned() } else { main })
}

fn brief_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("queue-briefs"))
}

fn brief_path(app: &AppHandle, id: i64) -> Result<PathBuf, String> {
    Ok(brief_dir(app)?.join(format!("{id}.md")))
}

/// The brief's long text: its files and approach, in markdown. Empty before the triager has written one.
pub fn brief(app: &AppHandle, id: i64) -> String {
    brief_path(app, id).and_then(|p| std::fs::read_to_string(p).map_err(|e| e.to_string())).unwrap_or_default()
}

pub fn remove_brief(app: &AppHandle, id: i64) {
    if let Ok(p) = brief_path(app, id) {
        let _ = std::fs::remove_file(p);
    }
}

/// The files listed under a brief's `## Files`.
fn brief_files(brief: &str) -> Vec<&str> {
    brief
        .split("## ")
        .find_map(|s| s.strip_prefix("Files\n"))
        .map(|s| s.lines().filter_map(|l| l.strip_prefix("- ")).collect())
        .unwrap_or_default()
}

/// The files listed in item `id`'s brief.
fn files(app: &AppHandle, id: i64) -> Vec<String> {
    brief_files(&brief(app, id)).into_iter().map(String::from).collect()
}

/// Whether two briefs' file lines (`path (part, part)`) change the same part of a file: both name one path, and
/// either line names no parts or the two share one. A brief with no files overlaps nothing.
/// shortcut: parts are matched as text, so one function named two ways does not block; use a model call if that bites.
fn same_part(a: &[String], b: &[String]) -> bool {
    let split = |l: &str| -> (String, Vec<String>) {
        let l = l.trim().trim_matches('`');
        match l.split_once(" (") {
            Some((path, rest)) => (
                path.trim().trim_matches('`').to_string(),
                rest.trim_end_matches(')').split(',').map(|p| p.trim().trim_matches('`').to_string()).filter(|p| !p.is_empty()).collect(),
            ),
            None => (l.to_string(), Vec::new()),
        }
    };
    a.iter().map(|l| split(l)).any(|(pa, xa)| {
        b.iter().map(|l| split(l)).any(|(pb, xb)| pa == pb && (xa.is_empty() || xb.is_empty() || xa.iter().any(|x| xb.contains(x))))
    })
}

/// Sets each queued item's `overlaps` to the running items whose briefs change the same part of a file, as
/// `to_start` decides it now; nothing about blocking is stored.
fn fill_overlaps(app: &AppHandle, items: &mut [QueueItem]) {
    let working: Vec<(i64, Vec<String>)> = items.iter().filter(|i| i.state == "working").map(|i| (i.id, files(app, i.id))).collect();
    if working.is_empty() {
        return;
    }
    for item in items.iter_mut().filter(|i| i.state == "queued") {
        let mine = files(app, item.id);
        item.overlaps = working.iter().filter(|(_, f)| same_part(&mine, f)).map(|(id, _)| *id).collect();
    }
}

/// The project's queue, each triaging item with its triager's newest step.
pub fn list(app: &AppHandle, project: &str) -> Result<Vec<QueueItem>, String> {
    let db = app.state::<Db>();
    let mut items = with_db(&db, |c| db::queue_items(c, project))?;
    fill_overlaps(app, &mut items);
    mark_force_starting(&mut items);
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

/// The branches of project `project`'s queue items that hold their pull request back from merging (`ready_to_merge`):
/// a worker on it (`working`, or `checks` while its checks run), or an item still open (`review` or `talking`) whose
/// live deklonk item (the Deklonk button's) has not finished; and the pull request of each live deklonk item, which no
/// queue item may have opened. `items` is every unarchived item (`db::all_queue_items`).
pub(crate) fn busy_branches<'a>(items: &'a [QueueItem], project: &str) -> Vec<&'a str> {
    let deklonked = |id: i64| items.iter().any(|d| d.kind.as_deref() == Some("deklonk") && d.parent_id == Some(id));
    let busy = |i: &QueueItem| match i.state.as_str() {
        "working" | "checks" => true,
        "review" | "talking" => deklonked(i.id),
        _ => false,
    };
    let ours = items.iter().filter(|i| i.project_id == project);
    let deklonking = ours.clone().filter(|i| i.kind.as_deref() == Some("deklonk")).flat_map(|i| i.merged_prs.iter().map(|p| p.branch.as_str()));
    ours.filter(|i| busy(i)).filter_map(|i| i.branch.as_deref()).chain(deklonking).collect()
}

/// Whether pull request `pr` (as `git::pull_requests` lists it) is ready to merge: open, checks passed (or the repository has
/// none), not a draft, no conflict with the default branch, no review still asked of someone but the `gh` user (`awaitingReview`), and its branch not in `busy` (`busy_branches`).
pub(crate) fn ready_to_merge(pr: &Value, busy: &[&str]) -> bool {
    pr["state"] != "MERGED"
        && matches!(pr["checks"]["state"].as_str(), Some("passed" | "none"))
        && pr["isDraft"] != true
        && pr["mergeable"] != "CONFLICTING"
        && pr["awaitingReview"] != true
        && !pr["headRefName"].as_str().is_some_and(|b| busy.contains(&b))
}

/// Sets `readyToMerge` (`ready_to_merge`) on each pull request in the list `prs`, which the page and the phone read.
pub(crate) fn mark_ready(prs: &mut Value, busy: &[&str]) {
    for pr in prs.as_array_mut().into_iter().flatten() {
        let ready = ready_to_merge(pr, busy);
        pr["readyToMerge"] = ready.into();
    }
}

/// Every project's queue items, each running worker's and conversation's `step` set to what its newest tool call does
/// (`sessions::last_intent`), which the page shows under its name and its pull request's row as what it is doing now.
pub fn list_all(app: &AppHandle) -> Result<Vec<QueueItem>, String> {
    let db = app.state::<Db>();
    let mut items = with_db(&db, db::all_queue_items)?;
    fill_overlaps(app, &mut items);
    mark_force_starting(&mut items);
    let deklonks: Vec<(i64, i64)> = items.iter().filter(|i| i.kind.as_deref() == Some("deklonk")).filter_map(|i| Some((i.parent_id?, i.id))).collect();
    for item in &mut items {
        item.deklonk = deklonks.iter().find(|(parent, _)| *parent == item.id).map(|(_, id)| *id);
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
        (item.agent_working, item.agent_asking, item.agent_asked, item.agent_tokens, item.agent_previews) = sessions::turn(&dir, s);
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
        let moves = stop.as_deref() == Some("rate_limit") && item.worker_pane.as_deref().is_some_and(|pane| can_move(app, &usage, p.automatic, pane));
        let stopped = item.state == "working"
            && has_stopped(item.agent_working, item.agent_asking, report_path(app, item.id)?.exists(), || turn_stopped(&usage, &dir, s));
        item.agent_blocked = sessions::blocked_reason(item.agent_asking, stop.as_deref(), moves, stopped);
    }
    Ok(items)
}

/// What a triager in Production mode is told on top of its persona: end each brief with a `/harness:deklonk` step.
const PRODUCTION_TRIAGE: &str = prompts::text(include_str!("../../prompts/production-triage.md"));

/// The triager's system prompt: its persona's instructions `body`, the `personas` a worker can run as, the project's
/// `contexts` (`context_map::section`, empty for none) and, for a project in Production mode, `PRODUCTION_TRIAGE`.
fn triage_rules(body: &str, personas: &[&personas::Persona], contexts: &str, production: bool) -> String {
    let mut rules = format!("{body}\n\nPersonas (name, own model, what it is for):\n");
    for p in personas {
        let model = if p.model.is_empty() { "the session's" } else { p.model.as_str() };
        rules.push_str(&format!("- {} ({model}): {}\n", p.name, p.description.replace('\n', " ")));
    }
    if !contexts.is_empty() {
        rules.push_str(&format!("\n{contexts}"));
    }
    if production {
        rules.push_str(&format!("\n{PRODUCTION_TRIAGE}\n"));
    }
    rules
}

/// Whether an agent without a terminal waits for the user: it has an open request (`pending`), or its reply ends in a
/// question written as text. The transcript's `asking` is also true for an AskUserQuestion (`transcript_asked`), which
/// this agent answers through its requests, so that one counts only as a request.
fn json_asking(transcript_asking: bool, transcript_asked: bool, pending: bool) -> bool {
    pending || (transcript_asking && !transcript_asked)
}

/// Whether a worker has stopped with its item unfinished: its turn ended (`turn_ended`, read only when it is needed)
/// before it wrote its report, and it is neither `asking` nor `working` (waiting on its own background task). A failed
/// command does not end a turn, so only the end of the whole turn counts.
fn has_stopped(working: bool, asking: bool, reported: bool, turn_ended: impl FnOnce() -> bool) -> bool {
    !working && !asking && !reported && turn_ended()
}

/// Whether session `s`'s turn ended (`usage::turn_ended`, with its transcript in `records`) on a prompt Harness wrote.
/// A turn that answers a message the user typed is a reply, not a stop.
fn turn_stopped(usage: &Path, records: &Path, s: &str) -> bool {
    crate::usage::turn_ended(usage, records, s) && !sessions::user_prompted_last(&records.join(format!("{s}.jsonl")))
}

/// Starts a triager for the item, which must already be Triaging under `triager_session_id`, on its own thread.
pub fn start(app: &AppHandle, id: i64, triager_session_id: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    let project = with_db(&db, |c| db::list_projects(c, true))?
        .into_iter()
        .find(|p| p.id == item.project_id)
        .ok_or("This item's project no longer exists.")?;
    let all = with_db(&db, personas::load)?.personas;
    let personas: Vec<&personas::Persona> = personas::for_work(&all).collect();
    let me = with_db(&db, |c| personas::role(c, personas::TRIAGER))?;
    let home_dir = home(app)?;
    let settings = with_db(&db, |c| crate::plugins::settings_for(c, &home_dir, &me.name))?.to_string();
    let account = with_db(&db, |c| accounts::pick(c, project.choice(), &crate::commands::settings::usage_dir(app)?))?;
    let login = accounts::login(&db, &account)?;
    let folder = triage_folder(app, &project, true)?;
    let attachments = data_dir(app)?.join("attachments");
    let plugin = crate::plugin_dir(app);

    // From the database at each triage, so the list cannot drift from the project's contexts.
    let contexts = crate::context_map::section(app, &project)?;
    let rules = triage_rules(&me.body, &personas, &contexts, project.production);
    let names: Vec<&str> = personas.iter().map(|p| p.name.as_str()).chain([""]).collect();
    let schema = json!({
        "type": "object",
        "properties": {
            "name": { "type": "string" },
            "description": { "type": "string" },
            "files": { "type": "array", "items": { "type": "string" } },
            "approach": { "type": "string" },
            "persona": { "enum": names },
            "model": { "enum": tmux::MODELS },
            "model_reason": { "type": "string" },
            "size": { "enum": SIZES },
            "category": { "enum": CATEGORIES },
            "move_to": { "type": "string" },
            "automerge": { "type": "boolean" },
            "automerge_reason": { "type": "string" },
            "clarify": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "question": { "type": "string" },
                        "header": { "type": "string" },
                        "options": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": { "label": { "type": "string" }, "description": { "type": "string" } },
                                "required": ["label", "description"],
                                "additionalProperties": false,
                            },
                        },
                        "multiSelect": { "type": "boolean" },
                    },
                    "required": ["question", "header", "options", "multiSelect"],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["name", "description", "files", "approach", "persona", "model", "model_reason", "size", "category", "automerge", "automerge_reason"],
        "additionalProperties": false,
    });

    let message = message(app, &item);
    let transcript = sessions::records_dir(&home(app)?.join(".claude"), &folder).join(format!("{triager_session_id}.jsonl"));
    let schema = schema.to_string();
    let session = triager_session_id.to_string();
    let tools = me.tool_flag();
    // Starts the triager on its persona's model (Opus when it has none), or on tmux::MODELS[m] after a retry;
    // --fallback-model covers a busy model, and the models below it in order.
    let spawn = move |m: usize| {
        let mut cmd = Command::new("claude");
        cmd.current_dir(&folder)
            .args(["-p", "--session-id", &session, "--model", tmux::MODELS[m]])
            .args(["--output-format", "json", "--json-schema", &schema])
            .args(["--tools", &tools, "--permission-mode", "dontAsk", "--settings", &settings])
            .args(["--strict-mcp-config", "--disable-slash-commands", "--exclude-dynamic-system-prompt-sections"])
            .args(["--append-system-prompt", &rules])
            .arg("--plugin-dir")
            .arg(&plugin)
            .arg("--add-dir")
            .arg(&attachments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if m + 1 < tmux::MODELS.len() {
            cmd.args(["--fallback-model", &tmux::MODELS[m + 1..].join(",")]);
        }
        login.apply(&mut cmd);
        cmd.spawn().map_err(|e| format!("Could not start Claude Code: {e}"))
    };
    let own = if me.model.is_empty() { "opus" } else { me.model.as_str() };
    let first = tmux::MODELS.iter().position(|m| *m == own).unwrap_or(0);
    let mut child = spawn(first)?;
    let app = app.clone();
    let triager_session_id = triager_session_id.to_string();
    // shortcut: a triager runs to its end even if its item is deleted meanwhile; its result is then dropped.
    std::thread::spawn(move || {
        let mut m = first;
        let result = loop {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(message.as_bytes());
            }
            let out = child.wait_with_output();
            let result = out.map_err(|e| e.to_string()).and_then(|o| finish(&app, id, &triager_session_id, &o.stdout, &o.stderr));
            match result {
                Err(e) if m + 1 < tmux::MODELS.len() && model_unavailable(&e) => {
                    m += 1;
                    // The failed run's transcript holds the session id, which Claude Code refuses to reuse while it exists.
                    let _ = std::fs::remove_file(&transcript);
                    match spawn(m) {
                        Ok(c) => child = c,
                        Err(e) => break Err(e),
                    }
                }
                r => break r,
            }
        };
        save_usage(&app, id, "triager", &transcript);
        if let Err(e) = result {
            let _ = with_db(&app.state::<Db>(), |c| db::fail_triage(c, id, &triager_session_id, &e));
        }
        nudge();
    });
    Ok(())
}

/// At app start: runs the triager again on each item whose triager failed, once and one at a time, so a
/// triage that always fails stays failed with its Retry button.
pub fn retry_failed(app: &AppHandle) {
    let db = app.state::<Db>();
    let Ok(ids) = with_db(&db, db::failed_triages) else { return };
    for id in ids {
        // The user may have deleted or retried it since the list was read.
        if !with_db(&db, |c| db::queue_item(c, id)).is_ok_and(|i| i.state == "failed") {
            continue;
        }
        let session = uuid::Uuid::new_v4().to_string();
        if with_db(&db, |c| db::start_triage(c, id, &session, None)).is_err() || crate::commands::queue::start_triager(app, id, &session).is_err() {
            continue;
        }
        // The next starts once this triager has written its brief or failed, or the item was deleted or taken by a Retry.
        while with_db(&db, |c| db::queue_item(c, id)).is_ok_and(|i| i.state == "triaging" && i.triager_session_id.as_deref() == Some(session.as_str())) {
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// Whether a triager failed because its model cannot be used on this account (no access, or out of usage credits),
/// so the next model down should try.
fn model_unavailable(error: &str) -> bool {
    let e = error.to_lowercase();
    ["out of usage credits", "switch to another model", "unrecognized_model", "not available", "do not have access", "don't have access", "may not have access"]
        .iter()
        .any(|p| e.contains(p))
}

/// What a triager's message adds after the item: a worker's report on the current brief, the user's note on it, or
/// that Harness wrote it for follow-up work on an open pull request.
const TRIAGE_REPORT: &str = prompts::text(include_str!("../../prompts/messages/triage-report.md"));
const TRIAGE_NOTE: &str = prompts::text(include_str!("../../prompts/messages/triage-note.md"));
const TRIAGE_FOLLOW_UP: &str = prompts::text(include_str!("../../prompts/messages/triage-follow-up.md"));
const TRIAGE_AGENT_WRITTEN: &str = prompts::text(include_str!("../../prompts/messages/triage-agent-written.md"));

/// What varies from run to run, after the fixed opening: the item, its images, and on a revision the note and the
/// current brief. The rest of the queue is left out, so no brief copies what blocks it; `to_start` works that out.
fn message(app: &AppHandle, item: &QueueItem) -> String {
    let mut m = format!("The item to triage:\n\n{}\n", item.text.trim());
    if !item.images.is_empty() {
        m.push_str("\nImages that come with it; Read each one:\n");
        item.images.iter().for_each(|i| m.push_str(&format!("- {i}\n")));
    }
    let current = || {
        format!(
            "The current brief:\n\nDescription: {}\nPersona: {}\nModel: {} ({})\nSize: {}\nCategory: {}\nAuto-merge: {} ({})\n\n{}\n",
            item.description.as_deref().unwrap_or_default(),
            item.persona.as_deref().filter(|p| !p.is_empty()).unwrap_or("none"),
            item.model.as_deref().unwrap_or_default(),
            item.model_reason.as_deref().unwrap_or_default(),
            item.size.as_deref().unwrap_or_default(),
            item.category.as_deref().unwrap_or_default(),
            if item.automerge { "yes" } else { "no" },
            item.automerge_reason.as_deref().unwrap_or_default(),
            brief(app, item.id).trim(),
        )
    };
    if let Some(report) = &item.worker_report {
        m.push('\n');
        m.push_str(&prompts::fill(TRIAGE_REPORT, &[("report", report.trim()), ("current", &current())]));
    } else if let Some(note) = &item.note {
        m.push('\n');
        m.push_str(&prompts::fill(TRIAGE_NOTE, &[("note", note.trim()), ("current", &current())]));
    } else if item.kind.is_some() {
        m.push('\n');
        m.push_str(&prompts::fill(TRIAGE_FOLLOW_UP, &[("current", &current())]));
    }
    if item.agent_written {
        m.push('\n');
        m.push_str(TRIAGE_AGENT_WRITTEN);
    }
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, false)).unwrap_or_default();
    m.push_str(&other_projects_section(&other_projects(projects, &item.project_id)));
    m
}

/// The projects among `projects` that are not archived and not `own`: those a triager's `move_to` may name.
fn other_projects(projects: Vec<db::Project>, own: &str) -> Vec<db::Project> {
    projects.into_iter().filter(|p| !p.archived && p.id != own).collect()
}

/// What a triager's message ends with: the projects its `move_to` may name, with their ids, names and the paths of
/// their project contexts; empty when there are none.
fn other_projects_section(others: &[db::Project]) -> String {
    if others.is_empty() {
        return String::new();
    }
    let mut s = String::from("\nThe other projects, which move_to may name (id: name, then the paths of its project contexts):\n");
    for p in others {
        let paths = p.context_paths();
        let paths = if paths.is_empty() { "no project contexts".to_string() } else { paths.join(", ") };
        s.push_str(&format!("- {}: {} ({paths})\n", p.id, p.name));
    }
    s
}

/// The project among `others` (`other_projects`) whose id is `move_to`, the triager's output.
fn move_target<'a>(move_to: &str, others: &'a [db::Project]) -> Option<&'a db::Project> {
    others.iter().find(|p| p.id == move_to.trim())
}

/// When the triager's output `b` names another project in `move_to`, moves item `id` there (`record_triage_move`) and
/// returns the new triager session; None when it names none, its own project or an unknown one, or another run has
/// taken the item.
fn triage_move(c: &rusqlite::Connection, id: i64, triager_session_id: &str, b: &Value) -> Result<Option<String>, String> {
    let Some(move_to) = b["move_to"].as_str() else { return Ok(None) };
    let Ok(item) = db::queue_item(c, id) else { return Ok(None) };
    let others = other_projects(db::list_projects(c, false)?, &item.project_id);
    match move_target(move_to, &others) {
        Some(to) => record_triage_move(c, id, triager_session_id, &to.id),
        None => Ok(None),
    }
}

/// Moves item `id`, Triaging under `triager_session_id`, to the bottom of project `to`'s queue, Triaging again under a
/// new session (commands::queue::move_item), which it returns; None when another run has taken the item. All or nothing.
fn record_triage_move(c: &rusqlite::Connection, id: i64, triager_session_id: &str, to: &str) -> Result<Option<String>, String> {
    let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
    if !db::hold_triaging(&tx, id, triager_session_id)? {
        return Ok(None);
    }
    let session = uuid::Uuid::new_v4().to_string();
    crate::commands::queue::move_item(&tx, id, to, Some(&session))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Some(session))
}

/// Saves the brief from the triager's output, or returns why there is none.
fn finish(app: &AppHandle, id: i64, triager_session_id: &str, stdout: &[u8], stderr: &[u8]) -> Result<(), String> {
    let out: Value = serde_json::from_slice(stdout).map_err(|_| {
        let err = String::from_utf8_lossy(stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it gave no answer");
        format!("The triager stopped: {last}")
    })?;
    let b = &out["structured_output"];
    if out["is_error"] == true || !b.is_object() {
        let why = out["result"].as_str().filter(|r| !r.is_empty()).unwrap_or("it returned no brief");
        return Err(format!("The triager failed: {why}"));
    }
    // An item for another project goes there without a word, and its triager there writes the brief.
    if let Some(session) = with_db(&app.state::<Db>(), |c| triage_move(c, id, triager_session_id, b))? {
        return crate::commands::queue::start_triager(app, id, &session);
    }
    let text = |k: &str| b[k].as_str().unwrap_or_default().trim().to_string();
    let files: Vec<String> = b["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(|f| format!("- {f}\n")).collect();
    let md = format!("## Files\n{}\n## Approach\n{}\n", files.concat(), text("approach"));
    let dir = brief_dir(app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not save the ticket: {e}"))?;
    // Under a new name and renamed only once the row takes it, so a dropped run never replaces a kept brief.
    let tmp = dir.join(format!("{id}-{triager_session_id}.md"));
    std::fs::write(&tmp, md).map_err(|e| format!("Could not save the ticket: {e}"))?;
    let brief = db::Brief {
        name: &text("name"),
        description: &text("description"),
        persona: &text("persona"),
        model: &text("model"),
        model_reason: &text("model_reason"),
        size: &text("size"),
        category: &text("category"),
        automerge: b["automerge"].as_bool().unwrap_or(false),
        automerge_reason: &text("automerge_reason"),
        clarify: &sessions::Ask::list(&b["clarify"]),
    };
    let db = app.state::<Db>();
    let kept = with_db(&db, |c| {
        let kept = db::finish_triage(c, id, triager_session_id, &brief)?;
        // Inside the lock, so the list never shows the new brief's row with the old file.
        if kept {
            std::fs::rename(&tmp, brief_path(app, id)?).map_err(|e| format!("Could not save the ticket: {e}"))?;
        }
        Ok(kept)
    });
    if !matches!(kept, Ok(true)) {
        let _ = std::fs::remove_file(&tmp);
    } else {
        if !brief.clarify.is_empty() {
            // The item waits in Clarify; its conversation puts the questions to the user.
            crate::commands::queue::start_clarify_talk(app, id);
        }
        nudge();
    }
    kept.map(|_| ())
}

/// The user dragged item `id` to Working: it ends its pause, goes to the top of its project's queue to run
/// now, and starts as soon as a place is free.
pub fn start_now(app: &AppHandle, id: i64) -> Result<(), String> {
    let db = app.state::<Db>();
    with_db(&db, |c| {
        let item = db::queue_item(c, id)?;
        let first = db::queue_items(c, &item.project_id)?.first().map(|i| i.id).filter(|&f| f != id);
        db::set_queue_overnight(c, id, false)?;
        db::set_queue_paused(c, id, false)?;
        db::move_queue_item(c, id, first)
    })?;
    nudge();
    Ok(())
}

/// "Do it now": starts a worker for item `id` at once, whatever its project's pause, the "Agents in parallel" limit and the
/// project's place in the list, none of which `start_worker` looks at (they live in `to_start`). Returns at once: the
/// start runs on a thread of its own, since it can wait seconds on `STARTING`, the git work and the agent's launch. A
/// failure is recorded on the item, as `step` records one (`fail_start`).
pub fn force_start(app: &AppHandle, id: i64) {
    // Until it starts: one that waits for a working tree is tried again at each `step`, still free to grow the pool.
    FORCED.lock().unwrap_or_else(|e| e.into_inner()).insert(id);
    // Before it returns, so the queue's next load lists the item under Working.
    FORCE_STARTING.lock().unwrap_or_else(|e| e.into_inner()).insert(id);
    let app = app.clone();
    std::thread::spawn(move || {
        let started = with_db(&app.state::<Db>(), |c| db::list_projects(c, false)).and_then(|projects| start_worker(&app, &projects, id, true));
        FORCE_STARTING.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        if let Err(e) = started.or_else(|e| fail_start(&app, id, &e)) {
            eprintln!("queue: item {id}: {e}");
        }
    });
}

/// The "do it now" items whose `force_start` thread is still running.
static FORCE_STARTING: LazyLock<Mutex<HashSet<i64>>> = LazyLock::new(Default::default);

/// Marks each queued item of `items` in `starting` as starting: its worker's start is under way. Once the worker runs
/// the item is no longer queued.
fn mark_starting(items: &mut [QueueItem], starting: &HashSet<i64>) {
    for item in items.iter_mut().filter(|i| i.state == "queued") {
        item.starting = starting.contains(&item.id);
    }
}

/// `mark_starting` with the items `force_start` is starting now.
fn mark_force_starting(items: &mut [QueueItem]) {
    mark_starting(items, &FORCE_STARTING.lock().unwrap_or_else(|e| e.into_inner()));
}

/// Records that item `id`'s worker could not start because of `error`: queued again for another try, or failed after
/// the last one (`db::fail_work`).
fn fail_start(app: &AppHandle, id: i64, error: &str) -> Result<(), String> {
    remove_worker_files(app, id);
    with_db(&app.state::<Db>(), |c| db::fail_work(c, id, "queued", &format!("The worker could not start: {error}")))
}

/// The "do it now" items not started yet (`force_start`).
static FORCED: LazyLock<Mutex<HashSet<i64>>> = LazyLock::new(Default::default);

/// Held for the whole of a worker's start, so `step` and `force_start` never start two workers for one item.
static STARTING: Mutex<()> = Mutex::new(());

/// The "Agents in parallel" setting: how many workers run at the same time, across all projects.
pub const AGENTS_AT_ONCE: &str = "agents_at_once";

/// The setting's value; until the user sets it, `recommended_agents`.
pub fn agents_at_once(c: &rusqlite::Connection) -> Result<usize, String> {
    if let Some(n) = db::get_setting(c, AGENTS_AT_ONCE)?.and_then(|v| v.parse().ok()).filter(|&n: &usize| n > 0) {
        return Ok(n);
    }
    Ok(recommended_agents(ram_gb()?))
}

/// The installed memory in GB (GiB, as macOS names it).
pub fn ram_gb() -> Result<u64, String> {
    let out = Command::new("sysctl").args(["-n", "hw.memsize"]).output().map_err(|e| e.to_string())?;
    let bytes: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap_or(0);
    Ok(bytes >> 30)
}

/// One worker per 4 GB of memory, at least one.
pub fn recommended_agents(ram_gb: u64) -> usize {
    (ram_gb / 4).max(1) as usize
}

/// One working tree per 4 GB of free disk space.
pub fn recommended_trees(free_gb: u64) -> usize {
    (free_gb / 4) as usize
}

/// The "Working trees" settings: how many working trees the two pools keep together (`TREES_MIN` to `TREES_MAX`), and
/// how many of them are the queue workers' pool; the conversations' pool has the rest.
pub const WORKING_TREES_TOTAL: &str = "working_trees_total";
pub const WORKER_TREES: &str = "worker_trees";
pub const TREES_MIN: usize = 4;
pub const TREES_MAX: usize = 16;

/// The saved total of working trees, within `TREES_MIN` to `TREES_MAX`; 8 until the user sets it.
pub fn working_trees_total(c: &rusqlite::Connection) -> Result<usize, String> {
    let saved = db::get_setting(c, WORKING_TREES_TOTAL)?.and_then(|v| v.parse().ok()).unwrap_or(8);
    Ok(saved.clamp(TREES_MIN, TREES_MAX))
}

/// How many working trees the queue workers' pool keeps (git.rs `worker_pool`): the saved split, at most the total;
/// half the total until the user sets it.
pub fn worker_pool_size(c: &rusqlite::Connection) -> Result<usize, String> {
    let total = working_trees_total(c)?;
    Ok(db::get_setting(c, WORKER_TREES)?.and_then(|v| v.parse().ok()).unwrap_or(total / 2).min(total))
}

/// How many working trees the conversations' pool keeps (git.rs `conversation_pool`): the total's rest.
pub fn conversation_pool_size(c: &rusqlite::Connection) -> Result<usize, String> {
    Ok(working_trees_total(c)? - worker_pool_size(c)?)
}

/// The setting that holds the ids of the projects whose queue is paused, as a JSON list: no new worker starts in them,
/// running ones carry on, and they do not hold lower projects back.
const QUEUE_PAUSED: &str = "queue_paused_projects";

pub fn paused(c: &rusqlite::Connection) -> Result<Vec<String>, String> {
    let saved = db::get_setting(c, QUEUE_PAUSED)?;
    Ok(saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()?.unwrap_or_default())
}

/// Pauses or resumes project `project`'s queue.
pub fn set_paused(c: &rusqlite::Connection, project: &str, on: bool) -> Result<(), String> {
    let mut list: Vec<String> = paused(c)?.into_iter().filter(|p| p != project).collect();
    if on {
        list.push(project.to_string());
    }
    db::set_setting(c, QUEUE_PAUSED, &serde_json::to_string(&list).map_err(|e| e.to_string())?)
}

/// The ids of the projects below the agent work line (`db::AGENT_LINE_BELOW`): none of their items start.
pub fn below_line(c: &rusqlite::Connection) -> Result<Vec<String>, String> {
    let saved = db::get_setting(c, db::AGENT_LINE_BELOW)?;
    Ok(saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()?.unwrap_or_default())
}

/// The ids of the projects in `projects` (in the order of the left-hand list) that get agents: those above the agent
/// work line whose queue is not paused.
pub fn agent_projects(c: &rusqlite::Connection, projects: &[db::Project]) -> Result<Vec<String>, String> {
    let (stopped, below) = (paused(c)?, below_line(c)?);
    Ok(projects.iter().map(|p| p.id.clone()).filter(|p| !stopped.contains(p) && !below.contains(p)).collect())
}

/// The setting that, before each project had its own Work in Progress Limit, capped how many queue items of all
/// projects were worked on at a time; a project with no saved limit still starts from it.
const WORKING_LIMIT: &str = "queue_working_limit";

/// How many of project `project`'s queue items may be worked on at a time: its saved limit, else the old global one,
/// else `max`; never more than "Agents in parallel" (`max`).
pub fn working_limit(c: &rusqlite::Connection, project: &str, max: usize) -> Result<usize, String> {
    let saved = match db::get_setting(c, &db::working_limit_key(project))? {
        Some(v) => Some(v),
        None => db::get_setting(c, WORKING_LIMIT)?,
    };
    Ok(saved.and_then(|v| v.parse().ok()).map_or(max, |n: usize| n.min(max)))
}

/// Each project's `working_limit` among `ids`, by id.
fn working_limits<'a>(c: &rusqlite::Connection, ids: &'a [String], max: usize) -> Result<HashMap<&'a str, usize>, String> {
    ids.iter().map(|p| Ok((p.as_str(), working_limit(c, p, max)?))).collect()
}

/// Saves project `project`'s limit, clamped to `max`; 0 starts none of its items.
pub fn set_working_limit(c: &rusqlite::Connection, project: &str, n: usize, max: usize) -> Result<(), String> {
    db::set_setting(c, &db::working_limit_key(project), &n.min(max).to_string())
}

/// Items that hold lower projects back until they leave the queue: any state but a conversation or an item it proposed
/// that the user has not added yet. Overnight items do not, so that a running one does not stop the next one at night.
fn holds(i: &QueueItem) -> bool {
    // A `merged` clean-up saved before Harness cleaned up after merges itself never starts, so it holds nothing.
    !matches!(i.state.as_str(), "talking" | "proposed" | "clarify") && !i.overnight && i.kind.as_deref() != Some("merged")
}

/// The local hours, from `NIGHT_START` up to `NIGHT_END`, in which an overnight item may start.
const NIGHT_START: i32 = 3;
const NIGHT_END: i32 = 7;

/// Whether the local time is inside the night window.
fn night() -> bool {
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    !unsafe { libc::localtime_r(&t, &mut tm) }.is_null() && (NIGHT_START..NIGHT_END).contains(&tm.tm_hour)
}

/// Which queued items start now, given every item (each project's in queue order), the projects that get agents (above
/// the agent work line and not paused, `agent_projects`) in the order of the left-hand list, and the limits on workers.
/// The projects take free places in that order: the first project's items first, and the places it cannot use pass to
/// the next, and so on down the list. An item starts only while fewer than `total` items of all projects work and fewer
/// than `limit` of its project's own (its Work in Progress Limit) do. Within each project, the items are walked in the
/// user's order and every free place is used: a queued item starts when it is not paused and changes no part of a file
/// that a running item or one started in this pass does; one that cannot is passed over. A draft (`triaging`) or held
/// (`hold`) item stops every item of its project below it; others, paused ones included, do not. An overnight item takes
/// no place in the order until it runs: when `night` is true and no project has an item that holds, the first overnight
/// queued item (project order, then queue order) starts instead. Also returns the first project with an item that
/// holds, and its count of such items.
/// shortcut: workers kept while their checks run (`checks`) take no place, so more panes than the limit may be open;
/// count them if memory runs short. `files` gives the file lines of an item's brief (`same_part`).
pub fn to_start(
    projects: &[String],
    items: &[QueueItem],
    limit: &dyn Fn(&str) -> usize,
    total: usize,
    night: bool,
    files: &dyn Fn(i64) -> Vec<String>,
) -> (Vec<i64>, Option<(String, usize)>) {
    let busy: Vec<&QueueItem> = items.iter().filter(|i| i.state == "working").collect();
    let can_start = |i: &QueueItem, picked: &[&QueueItem]| starts_beside(i, &busy, picked, limit(&i.project_id), total, files);
    let Some(first) = projects.iter().find(|p| holding_count(items, p) > 0) else {
        return (pick_overnight_item(projects, items, night, &can_start), None);
    };
    let mut picked: Vec<&QueueItem> = Vec::new();
    for project in projects {
        pick_project_items(items.iter().filter(|i| &i.project_id == project), &mut picked, &can_start);
    }
    (picked.iter().map(|i| i.id).collect(), Some((first.clone(), holding_count(items, first))))
}

/// How many of project `project`'s items `holds`.
fn holding_count(items: &[QueueItem], project: &str) -> usize {
    items.iter().filter(|i| i.project_id == project && holds(i)).count()
}

/// Whether queued item `i` may start in `to_start` beside the `busy` and `picked` items: fewer than `total` of them
/// and fewer than `limit` of its own project's.
fn starts_beside(i: &QueueItem, busy: &[&QueueItem], picked: &[&QueueItem], limit: usize, total: usize, files: &dyn Fn(i64) -> Vec<String>) -> bool {
    let own = busy.iter().chain(picked).filter(|b| b.project_id == i.project_id).count();
    i.state == "queued" && !i.paused && busy.len() + picked.len() < total && own < limit && !busy.iter().chain(picked).any(|b| same_part(&files(i.id), &files(b.id)))
        // A clean-up item saved before Harness cleaned up after merges itself never starts.
        && i.kind.as_deref() != Some("merged")
}

/// With no project holding the queue: at `night`, the first overnight queued item (project order, then queue order),
/// if it can start; otherwise nothing.
fn pick_overnight_item(projects: &[String], items: &[QueueItem], night: bool, can_start: &dyn Fn(&QueueItem, &[&QueueItem]) -> bool) -> Vec<i64> {
    if !night {
        return Vec::new();
    }
    let next = projects.iter().find_map(|p| items.iter().find(|i| &i.project_id == p && i.overnight && i.state == "queued"));
    next.filter(|i| can_start(i, &[])).map(|i| i.id).into_iter().collect()
}

/// Whether item `i` takes a place in a project's order. A conversation, an item it proposed that the user has not added
/// yet, an item waiting for the user's answers, and an overnight item not yet running take none.
fn takes_place(i: &QueueItem) -> bool {
    !matches!(i.state.as_str(), "talking" | "proposed" | "clarify") && !(i.overnight && i.state != "working")
}

/// Walks one project's `items` in order, adding to `picked` each that `can_start`, until a draft (`triaging`) or held
/// (`hold`) item stops the rest.
fn pick_project_items<'a>(items: impl Iterator<Item = &'a QueueItem>, picked: &mut Vec<&'a QueueItem>, can_start: &dyn Fn(&QueueItem, &[&QueueItem]) -> bool) {
    for i in items.filter(|i| takes_place(i)) {
        if matches!(i.state.as_str(), "triaging" | "hold") {
            break;
        }
        if can_start(i, picked) {
            picked.push(i);
        }
    }
}

/// Why project `project`'s queued items do not start, for its column.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ahead {
    /// The project above it whose queue takes the agents first, and that project's count of items left in its queue.
    Waits(String, usize),
    /// It is below the agent work line: none of its items start.
    BelowLine,
}

/// For project `project`'s column: why its queued items do not start, if a project ahead of it or the agent work line
/// is the reason (`project_ahead`).
pub fn ahead(app: &AppHandle, project: &str) -> Result<Option<Ahead>, String> {
    with_db(&app.state::<Db>(), |c| project_ahead(c, project, &|id| files(app, id)))
}

/// `ahead`, read from the database `c`: `BelowLine` for a project below the agent work line; for one above it that has
/// items queued, none running and none that `to_start` would start now, the first project above it with items.
/// Nothing for a paused project, whose column says so. `files` gives the file lines of an item's brief.
pub(crate) fn project_ahead(c: &rusqlite::Connection, project: &str, files: &dyn Fn(i64) -> Vec<String>) -> Result<Option<Ahead>, String> {
    if paused(c)?.iter().any(|p| p == project) {
        return Ok(None);
    }
    if below_line(c)?.iter().any(|p| p == project) {
        return Ok(Some(Ahead::BelowLine));
    }
    let projects = db::list_projects(c, false)?;
    let items = db::all_queue_items(c)?;
    if !waits_to_start(&items, project) {
        return Ok(None);
    }
    let ids = agent_projects(c, &projects)?;
    let total = agents_at_once(c)?;
    let limits = working_limits(c, &ids, total)?;
    let limit = |p: &str| limits.get(p).copied().unwrap_or(total);
    let holder = holding_project(&ids, &items, project, &limit, total, files);
    Ok(holder.and_then(|(id, n)| projects.into_iter().find(|p| p.id == id).map(|p| Ahead::Waits(p.name, n))))
}

/// Whether project `project` has items queued in `items` and none working.
fn waits_to_start(items: &[QueueItem], project: &str) -> bool {
    let mine = |i: &&QueueItem| i.project_id == project;
    !items.iter().filter(mine).any(|i| i.state == "working") && items.iter().filter(mine).any(|i| i.state == "queued")
}

/// The id of the project in `ids` (the projects that get agents, in order) that project `project` waits for, with its
/// count of items left: when `to_start` with these limits would start none of `project`'s items, the first project
/// above it that has items that hold. Nothing when one of its items would start, or no project above it has items.
fn holding_project(ids: &[String], items: &[QueueItem], project: &str, limit: &dyn Fn(&str) -> usize, total: usize, files: &dyn Fn(i64) -> Vec<String>) -> Option<(String, usize)> {
    let picked = to_start(ids, items, limit, total, false, files).0;
    if items.iter().any(|i| i.project_id == project && picked.contains(&i.id)) {
        return None;
    }
    let above = &ids[..ids.iter().position(|p| p == project)?];
    above.iter().find(|p| holding_count(items, p) > 0).map(|p| (p.clone(), holding_count(items, p)))
}

/// Wakes `watch` at once rather than at its next tick.
static WAKE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Asks `watch` to look at the queues now: an item was queued, a worker ended, the setting changed.
pub fn nudge() {
    *WAKE.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
    WAKE.1.notify_one();
}

/// Looks at every queue when Harness starts, when nudged, and every few seconds, which also catches a reordered
/// project list and a worker's pane closing: reads workers' reports, then starts what `to_start` says.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            if let Err(e) = step(&app) {
                eprintln!("queue: {e}");
            }
            let woken = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
            let mut woken = WAKE.1.wait_timeout_while(woken, Duration::from_secs(5), |w| !*w).map(|(w, _)| w).unwrap_or_else(|e| e.into_inner().0);
            *woken = false;
        }
    });
}

fn step(app: &AppHandle) -> Result<(), String> {
    watch_disk(app);
    crate::context_map::step(app);
    // First, so no check below takes an agent that died (a Mac sleep, a crash, a quit) for a worker that stopped.
    restart_agents(app);
    // Without tmux's list, every worker would look gone.
    let Some(mut live) = sessions::live_panes() else { return Ok(()) };
    live.extend(crate::agent::live());
    let db = app.state::<Db>();
    // Cleanup items a conversation added from outside the app (main.rs `queue_cleanup`) wait here for a triager.
    for id in with_db(&db, db::untriaged)? {
        let session = uuid::Uuid::new_v4().to_string();
        with_db(&db, |c| db::start_triage(c, id, &session, None))?;
        crate::commands::queue::start_triager(app, id, &session)?;
    }
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let claude = home(app)?.join(".claude");
    for item in with_db(&db, db::all_queue_items)? {
        if let Err(e) = note_question(app, &claude, &projects, &item) {
            eprintln!("queue: item {}: {e}", item.id);
        }
        // Mid-switch between a terminal and JSON, its pane is neither.
        if switching(item.id) {
            continue;
        }
        match item.state.as_str() {
            "working" => check_worker(app, &projects, &item, &live)?,
            // A conversation whose pane closed has ended.
            "talking" if !item.worker_pane.as_ref().is_some_and(|p| live.contains(p)) && !STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).contains(&item.id) => {
                remove_worker_files(app, item.id);
                record_usage(app, &item);
                with_db(&db, |c| db::archive_queue_item(c, item.id, false))?;
            }
            "checks" | "review" => {
                if let Err(e) = check_pr(app, &projects, &item, &live) {
                    eprintln!("queue: item {}: {e}", item.id);
                }
            }
            _ => {}
        }
    }
    if let Err(e) = deliver_messages(app, &live) {
        eprintln!("queue: could not post the messages left for conversations: {e}");
    }
    // Paused projects and those below the agent work line neither start items nor hold lower ones back; their running
    // workers still count toward the limit.
    let ids = with_db(&db, |c| agent_projects(c, &projects))?;
    let items = with_db(&db, db::all_queue_items)?;
    let total = with_db(&db, agents_at_once)?;
    let limits = with_db(&db, |c| working_limits(c, &ids, total))?;
    let forced: Vec<i64> = {
        let mut f = FORCED.lock().unwrap_or_else(|e| e.into_inner());
        f.retain(|id| items.iter().any(|i| i.id == *id && i.state == "queued"));
        f.iter().copied().collect()
    };
    let picked = to_start(&ids, &items, &|p| limits.get(p).copied().unwrap_or(total), total, night(), &|id| files(app, id)).0;
    for id in oldest_first(&picked, &forced, &items) {
        if let Err(e) = start_worker(app, &projects, id, forced.contains(&id)) {
            fail_start(app, id, &e)?;
        }
    }
    Ok(())
}

/// Records when a running worker or conversation starts and stops waiting on a question to the user.
fn note_question(app: &AppHandle, claude: &Path, projects: &[db::Project], item: &QueueItem) -> Result<(), String> {
    let (true, Some(s), Some(p)) = (matches!(item.state.as_str(), "working" | "checks" | "talking"), &item.worker_session_id, projects.iter().find(|p| p.id == item.project_id)) else {
        return Ok(());
    };
    let asking = sessions::turn(&sessions::records_dir(claude, &main_folder(app, p)?), s).1;
    let db = app.state::<Db>();
    let asked = with_db(&db, |c| db::last_event(c, item.id, &["asked", "answered"]))?.as_deref() == Some("asked");
    if asking != asked {
        with_db(&db, |c| db::add_event(c, item.id, if asking { "asked" } else { "answered" }, None))?;
    }
    Ok(())
}

/// Saves what the session whose transcript is `transcript` (`<session>.jsonl`) used for item `id`, as `role`. A failure
/// is only logged: usage is a record of the work, not part of it.
fn save_usage(app: &AppHandle, id: i64, role: &str, transcript: &Path) {
    let (true, Some(dir), Some(session)) = (transcript.exists(), transcript.parent(), transcript.file_stem().and_then(|s| s.to_str())) else { return };
    let u = sessions::usage(dir, session);
    if let Err(e) = with_db(&app.state::<Db>(), |c| db::save_usage(c, id, role, session, &u)) {
        eprintln!("queue: item {id}: usage: {e}");
    }
}

/// Saves what the worker or conversation of `item` has used so far; called as each of its sessions ends.
// shortcut: a conversation that fell back to another model keeps only its last session; save each if that matters.
pub fn record_usage(app: &AppHandle, item: &QueueItem) {
    let Some(session) = &item.worker_session_id else { return };
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, true)).unwrap_or_default();
    let (Some(p), Ok(home)) = (projects.iter().find(|p| p.id == item.project_id), home(app)) else { return };
    let Ok(folder) = main_folder(app, p) else { return };
    let role = if item.kind.as_deref() == Some("conversation") { "conversation" } else { "worker" };
    save_usage(app, item.id, role, &sessions::records_dir(&home.join(".claude"), &folder).join(format!("{session}.jsonl")));
}

fn report_path(app: &AppHandle, id: i64) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("queue-reports").join(format!("{id}.md")))
}

/// Removes the files a worker's start wrote for item `id`: its message, if `claude` never read it, and its rules.
pub fn remove_worker_files(app: &AppHandle, id: i64) {
    if let Ok(data) = data_dir(app) {
        let _ = std::fs::remove_file(data.join("queue-prompts").join(format!("{id}.md")));
        let _ = std::fs::remove_file(data.join(format!("worker-rules-{id}.md")));
        let _ = std::fs::remove_file(data.join(format!("launch-{id}.sh")));
    }
}

/// Saves the command line item `id`'s `claude` was last started or resumed with, for its Raw prompt tab (`raw_prompt`).
fn save_launch(data: &Path, id: i64, command: &str) -> Result<(), String> {
    std::fs::write(data.join(format!("launch-{id}.sh")), format!("{command}\n")).map_err(|e| format!("Could not save the launch command: {e}"))
}

/// The text item `id`'s agent was started with, rebuilt from the files Claude Code reads, in the order it sends them.
// shortcut: rebuilt from the same files, not captured; a byte-exact copy needs the first API request logged through a proxy.
pub fn raw_prompt(app: &AppHandle, id: i64) -> Result<String, String> {
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    let projects = with_db(&db, |c| db::list_projects(c, true))?;
    let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This project no longer exists.")?;
    let folder = main_folder(app, project)?;
    let persona = if item.kind.as_deref() == Some("conversation") { Some(CONVERSATION_PERSONA) } else { item.persona.as_deref() };
    Ok(prompt_sections(&home(app)?, &data_dir(app)?, id, persona, &folder, item.worker_session_id.as_deref()))
}

/// `raw_prompt`'s text: each source under a heading that names its file. `folder` is where `claude` runs.
fn prompt_sections(home: &Path, data: &Path, id: i64, persona: Option<&str>, folder: &str, session: Option<&str>) -> String {
    let mut out = String::new();
    let mut add = |name: &str, text: Option<String>| {
        if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            out += &format!("===== {name} =====\n\n{}\n\n", t.trim_end());
        }
    };
    let read = |p: &Path| std::fs::read_to_string(p).ok();
    let md = |dir: &Path| {
        let mut f: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "md")).collect();
        f.sort();
        f
    };
    let launch = data.join(format!("launch-{id}.sh"));
    add(&format!("Command line: {}", launch.display()), read(&launch));
    let rules = data.join(format!("worker-rules-{id}.md"));
    add(&format!("--append-system-prompt-file: {}", rules.display()), read(&rules));
    if let Some(p) = persona.filter(|p| !p.is_empty()) {
        let agents = data.join(crate::commands::settings::AGENTS_FILE);
        let prompt = read(&agents).and_then(|a| serde_json::from_str::<serde_json::Value>(&a).ok()).and_then(|a| a[p]["prompt"].as_str().map(String::from));
        add(&format!("--agent {p}: {}", agents.display()), prompt);
    }
    let claude = home.join(".claude");
    let user = claude.join("CLAUDE.md");
    add(&user.to_string_lossy(), read(&user));
    for f in md(&claude.join("rules")) {
        add(&f.to_string_lossy(), read(&f));
    }
    // Claude Code reads the CLAUDE.md files of the folder it runs in and of each folder above it, the top one first.
    let mut dirs: Vec<&Path> = Path::new(folder).ancestors().collect();
    dirs.reverse();
    for d in &dirs {
        for f in [d.join("CLAUDE.md"), d.join(".claude/CLAUDE.md"), d.join("CLAUDE.local.md")] {
            add(&f.to_string_lossy(), read(&f));
        }
    }
    for f in md(&Path::new(folder).join(".claude/rules")) {
        add(&f.to_string_lossy(), read(&f));
    }
    let records = sessions::records_dir(&claude, folder);
    let memory = records.join("memory/MEMORY.md");
    add(&memory.to_string_lossy(), read(&memory));
    if let Some(s) = session {
        let transcript = records.join(format!("{s}.jsonl"));
        add(&format!("First message: {}", transcript.display()), read(&transcript).and_then(|t| first_message(&t)));
    }
    out
}

/// The text of the first user message in a transcript's JSONL.
fn first_message(jsonl: &str) -> Option<String> {
    jsonl.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).filter(|r| r["type"] == "user").find_map(|r| {
        let c = &r["message"]["content"];
        c.as_str().map(String::from).or_else(|| c.as_array()?.iter().find_map(|b| b["text"].as_str().map(String::from)))
    })
}

/// The pull request numbers a `done` report gives, as `#123`, in order: the first is the item's.
fn report_prs(report: &str) -> Vec<i64> {
    report.split(|c: char| c.is_whitespace()).filter_map(|w| w.trim_end_matches(['.', ',', ':', ')']).strip_prefix('#')?.parse().ok()).collect()
}

/// Whether a pull request's description has the deklonk "Before and after" table (a header with Function, Branches,
/// Coverage and CRAP columns, others allowed) and every function in it, after the change, is at 100% coverage with a
/// CRAP score below 10. A row whose function is marked `(before)` is skipped; a `before → after` cell, or separate
/// before and after columns, give the after value.
fn deklonk_ready(body: &str) -> bool {
    // (function, coverage, crap) columns of the table being read.
    let mut cols: Option<(usize, usize, usize)> = None;
    let mut rows = 0;
    for line in body.lines().map(str::trim) {
        if !line.starts_with('|') {
            cols = None;
            continue;
        }
        let row: Vec<String> = line.trim_matches('|').split('|').map(|c| c.trim().to_lowercase()).collect();
        let Some((function, coverage, crap)) = cols else {
            cols = find_table_columns(&row);
            continue;
        };
        if skips_row(&row, function) {
            continue;
        }
        if read_after_value(&row, coverage) != Some(100.0) || !read_after_value(&row, crap).is_some_and(|c| c < 10.0) {
            return false;
        }
        rows += 1;
    }
    rows > 0
}

/// The (function, coverage, crap) columns of a deklonk table whose header is `row`, one with a Branches column; None for
/// any other row.
fn find_table_columns(row: &[String]) -> Option<(usize, usize, usize)> {
    find_column(row, "branches")?;
    find_column(row, "function").zip(find_column(row, "coverage")).zip(find_column(row, "crap")).map(|((f, c), r)| (f, c, r))
}

/// The header cell of `row` that names `name`: one also marked "after", else the first not marked "before".
fn find_column(row: &[String], name: &str) -> Option<usize> {
    let named: Vec<usize> = (0..row.len()).filter(|&i| row[i].contains(name)).collect();
    named.iter().find(|&&i| row[i].contains("after")).or_else(|| named.iter().find(|&&i| !row[i].contains("before"))).copied()
}

/// Whether table row `row` is the header's separator or a function marked `(before)`.
fn skips_row(row: &[String], function: usize) -> bool {
    row.iter().all(|c| c.chars().all(|ch| matches!(ch, '-' | ':' | ' '))) || row.get(function).is_some_and(|f| f.contains("(before)"))
}

/// The number in cell `i` of `row` after the change: the last of a `before → after` cell, without `*`, `` ` `` or `%`.
fn read_after_value(row: &[String], i: usize) -> Option<f64> {
    let cell = row.get(i)?;
    let cell = cell.rsplit("->").next()?.rsplit('→').next()?;
    cell.trim_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '`' | '%')).parse().ok()
}

/// The main checkout of the repository that holds the item's working tree: where its pull request is.
fn repo_folder(item: &QueueItem) -> Option<String> {
    item.worktree.as_deref().filter(|w| !w.is_empty()).and_then(|w| crate::git::main_checkout(Path::new(w)))
}

/// The `owner/repo` of the first `github.com/OWNER/REPO/pull/NUMBER` link in `report`.
fn report_repo(report: &str, number: i64) -> Option<String> {
    report.split("github.com/").skip(1).find_map(|s| {
        let mut p = s.split('/');
        let (owner, repo, pull, n) = (p.next()?, p.next()?, p.next()?, p.next()?);
        let n: String = n.chars().take_while(char::is_ascii_digit).collect();
        (pull == "pull" && n.parse() == Ok(number)).then(|| format!("{owner}/{repo}"))
    })
}

/// Where `gh` finds the item's pull request `number`: the project context whose `origin` is the repository a link in the
/// report names, since a worker can open it in a repository other than its working tree's; else `repo_folder`.
fn pr_folder(projects: &[db::Project], item: &QueueItem, report: &str, number: i64) -> Option<String> {
    let folders = projects.iter().filter(|p| p.id == item.project_id).flat_map(|p| &p.project_contexts);
    report_repo(report, number)
        .and_then(|repo| folders.map(|f| &f.path).find(|f| crate::git::origin_is(Path::new(f), &repo)).cloned())
        .or_else(|| repo_folder(item))
}

/// Acts on a working item's report: `done` with a pull request number keeps the worker while the checks run
/// (`check_pr`), `done` without one closes the worker and puts the item in review (a conflict or checks item is archived), `brief wrong` closes the worker, puts the
/// item in Clarify and opens a conversation with the user on it, anything else closes the worker and sends the item back to the
/// triager with the report. With no report, an item whose pane is gone starts again, up to db::WORK_ATTEMPTS times.
fn check_worker(app: &AppHandle, projects: &[db::Project], item: &QueueItem, live: &std::collections::HashSet<String>) -> Result<(), String> {
    let db = app.state::<Db>();
    let pane = item.worker_pane.clone().unwrap_or_default();
    let path = report_path(app, item.id)?;
    let Ok(report) = std::fs::read_to_string(&path) else {
        if !live.contains(&pane) {
            remove_worker_files(app, item.id);
            record_usage(app, item);
            let error = "The worker stopped without writing its report, twice. Its page shows how far it got.";
            with_db(&db, |c| db::fail_work(c, item.id, "working", error))?;
        }
        return Ok(());
    };
    let _ = std::fs::remove_file(&path);
    let done = report.lines().next().is_some_and(|l| l.trim() == "done");
    if sends_back_done(done, live.contains(&pane), item.worktree.as_deref(), &crate::git::dirty) {
        let worktree = item.worktree.as_deref().unwrap_or_default();
        return tmux::send_auto(&pane, &[], &prompts::fill(DIRTY_DONE, &[("worktree", worktree), ("report", &path.to_string_lossy())]));
    }
    record_usage(app, item);
    if done {
        with_db(&db, |c| db::save_report(c, item.id, report.trim()))?;
    }
    remove_worker_files(app, item.id);
    let number = report_prs(&report).first().copied();
    let folder = number
        .and_then(|n| pr_folder(projects, item, &report, n))
        .or_else(|| item.pr_folder.clone())
        .or_else(|| projects.iter().find(|p| p.id == item.project_id).and_then(|p| main_folder(app, p).ok()));
    if let (true, Some(number), Some(folder)) = (done, number, folder) {
        with_db(&db, |c| db::await_checks(c, item.id, number, &folder))?;
        return Ok(());
    }
    if done && archives_when_ready(item) {
        return archive_checked_item(app, item, &pane);
    }
    let _ = tmux::kill_pane(&pane);
    if done {
        return with_db(&db, |c| db::review_work(c, item.id));
    }
    with_db(&db, |c| db::add_event(c, item.id, "report", None))?;
    if report.lines().next().is_some_and(|l| l.trim() == "brief wrong") {
        with_db(&db, |c| db::report_brief_wrong(c, item.id, report.trim()))?;
        crate::commands::queue::start_clarify_talk(app, item.id);
        return Ok(());
    }
    let session = uuid::Uuid::new_v4().to_string();
    with_db(&db, |c| db::report_work(c, item.id, &session, report.trim()))?;
    crate::commands::queue::start_triager(app, item.id, &session)
}

/// What a worker whose `done` report came from a working tree with uncommitted files is told (`sends_back_done`).
const DIRTY_DONE: &str = prompts::text(include_str!("../../prompts/messages/dirty-done.md"));

/// Whether a `done` report goes back to its worker unread: its pane still runs (`live`) and its working tree
/// `worktree` has uncommitted files (`dirty`, git.rs's in the app), which Harness would stash when it gives the tree to
/// another item.
fn sends_back_done(done: bool, live: bool, worktree: Option<&str>, dirty: &dyn Fn(&Path) -> bool) -> bool {
    done && live && worktree.map(Path::new).is_some_and(|w| w.is_dir() && dirty(w))
}

/// How often a kept worker's pull request is read with `gh`.
const CHECKS_EVERY: Duration = Duration::from_secs(30);
static CHECKED: LazyLock<Mutex<HashMap<i64, Instant>>> = LazyLock::new(Mutex::default);

/// `check_pr` reads a kept worker's pull request. The pure helpers below decide from `gh pr view`'s JSON and the item
/// (`conflict_event`, `changed_head_branch`, `merges_itself`, `pr_outcome`); `check_pr` and the
/// functions after it only fetch and act. Merged closes the worker and archives the item; closed closes the worker and
/// stops the item, noting it in the brief; checks passed (or none), not a draft and no conflict close the worker and put the
/// item in review until the merge (a conflict or checks item is archived instead: the pull request's own item waits for the merge). Harness merges a
/// deklonk item's pull request once its checks pass
/// (`merge_when_ready`; a conflict gets a conflict item instead). Failed checks on a head not yet seen go to the worker
/// as a message, or, if its pane is gone, back to the queue for a new worker. Still running: wait, and an item in
/// review goes back to waiting on its checks.
///
/// What a worker kept for its pull request is told when the checks fail (`report_failure`).
const CHECKS_FAILED: &str = prompts::text(include_str!("../../prompts/messages/checks-failed.md"));

/// The state of the checks on pull request `pr`, as `gh pr view` or `gh pr list` gives it (`crate::git::checks`).
fn pr_checks(pr: &Value) -> Value {
    crate::git::checks(pr["statusCheckRollup"].as_array().map_or(&[][..], |v| v), &pr["headRefOid"])
}

/// The event to add when whether pull request `pr` conflicts differs from what the `last` conflict event said:
/// `conflict` or `conflict_cleared`.
fn conflict_event(pr: &Value, last: Option<&str>) -> Option<&'static str> {
    let conflict = pr["mergeable"] == "CONFLICTING";
    (conflict != (last == Some("conflict"))).then_some(if conflict { "conflict" } else { "conflict_cleared" })
}

/// Pull request `pr`'s head branch when it is not `item`'s: a worker that opened a pull request of its own from
/// another's branch has it from now on.
fn changed_head_branch<'a>(pr: &'a Value, item: &QueueItem) -> Option<&'a str> {
    pr["headRefName"].as_str().filter(|b| !b.is_empty() && item.branch.as_deref() != Some(b))
}

/// What `check_pr` does with an item once it has read its pull request.
#[derive(Debug, PartialEq)]
enum PrOutcome {
    /// Merged, or ready (as `Review`) for a conflict or checks item, whose pull request's own item waits for the merge: close
    /// the worker and archive the item.
    Archive,
    /// Closed without a merge: close the worker; the item is stopped until the user starts it again.
    Stop,
    /// Open, checks passed (or none), not a draft and no conflict: close the worker; the item waits in review for the merge.
    Review,
    /// Checks running, a failure already told, a draft or a conflict: wait; an item in review goes back to checks.
    Wait,
    /// Checks failed on a head not yet told: tell the worker, or requeue the item.
    Failed,
}

/// Conflict and checks items fix a pull request that has its own item, so they skip review once the work is done.
fn archives_when_ready(item: &QueueItem) -> bool {
    matches!(item.kind.as_deref(), Some("conflict" | "checks"))
}

/// The outcome for `item` of pull request `pr` with checks `checks` (`pr_checks`).
fn pr_outcome(pr: &Value, checks: &Value, item: &QueueItem) -> PrOutcome {
    match pr["state"].as_str() {
        Some("MERGED") => PrOutcome::Archive,
        Some("CLOSED") => PrOutcome::Stop,
        _ if matches!(checks["state"].as_str(), Some("passed" | "none")) && pr["isDraft"] != true && pr["mergeable"] != "CONFLICTING" => {
            if archives_when_ready(item) { PrOutcome::Archive } else { PrOutcome::Review }
        }
        _ if checks["state"] == "failed" && item.checks_head.as_deref() != Some(pr["headRefOid"].as_str().unwrap_or_default()) => PrOutcome::Failed,
        _ => PrOutcome::Wait,
    }
}

/// Reads `item`'s pull request every `CHECKS_EVERY` and acts on it: fetch (`current_pr_folder`, `view_pr`), record
/// (`note_pr_changes`, `add_pr_follow_ups`), decide (`pr_outcome`), act.
fn check_pr(app: &AppHandle, projects: &[db::Project], item: &QueueItem, live: &std::collections::HashSet<String>) -> Result<(), String> {
    if !due_for_check(item.id) {
        return Ok(());
    }
    // In review without a pull request: nothing to read.
    let (Some(number), Some(folder)) = (item.pr_number, item.pr_folder.as_deref()) else { return Ok(()) };
    let folder = current_pr_folder(app, projects, item, number, folder)?;
    let pr = view_pr(&folder, number)?;
    let checks = pr_checks(&pr);
    note_pr_changes(app, &folder, item, &pr, &checks)?;
    add_pr_follow_ups(app, &folder, item, number, &pr)?;
    let pane = item.worker_pane.as_deref().unwrap_or_default();
    let outcome = pr_outcome(&pr, &checks, item);
    let db = app.state::<Db>();
    match outcome {
        PrOutcome::Archive => return archive_checked_item(app, item, pane),
        PrOutcome::Stop => {
            close_worker(app, item, pane);
            CHECKED.lock().unwrap_or_else(|e| e.into_inner()).remove(&item.id);
            note_closed_pr(app, item.id, number, &pr)?;
            return with_db(&db, |c| db::stop_checks(c, item.id));
        }
        PrOutcome::Review if item.state != "review" => {
            close_worker(app, item, pane);
            with_db(&db, |c| db::review_checks(c, item.id))?;
        }
        PrOutcome::Wait if item.state == "review" => with_db(&db, |c| db::rerun_checks(c, item.id))?,
        _ => {}
    }
    // A pull request just opened: save its view now, so it opens at once when clicked.
    if item.pr_url.is_none() {
        crate::commands::prs::prefetch_pr_view(app, &folder, number as u32);
    }
    if outcome == PrOutcome::Failed {
        return report_failure(app, item, number, live, &pr, &checks);
    }
    let url = pr["url"].as_str().unwrap_or_default();
    if item.pr_url.as_deref() != Some(url) {
        with_db(&app.state::<Db>(), |c| db::saw_checks(c, item.id, url, item.checks_head.as_deref().unwrap_or_default()))?;
    }
    Ok(())
}

/// Whether `CHECKS_EVERY` has passed since item `id`'s pull request was last read; if so, notes that it is read now.
fn due_for_check(id: i64) -> bool {
    let mut checked = CHECKED.lock().unwrap_or_else(|e| e.into_inner());
    if checked.get(&id).is_some_and(|t| t.elapsed() < CHECKS_EVERY) {
        return false;
    }
    checked.insert(id, Instant::now());
    true
}

/// The folder `gh` reads `item`'s pull request `number` in, stored as `folder`. Corrects a folder stored before
/// `check_worker` read it from the working tree or the report's link.
fn current_pr_folder(app: &AppHandle, projects: &[db::Project], item: &QueueItem, number: i64, folder: &str) -> Result<String, String> {
    let report = item.worker_report.as_deref().unwrap_or_default();
    let Some(moved) = pr_folder(projects, item, report, number).filter(|f| f != folder) else { return Ok(folder.to_string()) };
    with_db(&app.state::<Db>(), |c| db::set_pr_folder(c, item.id, &moved))?;
    Ok(moved)
}

/// Pull request `number` in `folder`, with the fields `check_pr` reads, as `gh pr view` gives it.
fn view_pr(folder: &str, number: i64) -> Result<Value, String> {
    let fields = "state,url,title,body,headRefName,headRefOid,statusCheckRollup,mergeable,isDraft";
    let out = crate::git::run("gh", Path::new(folder), &["pr", "view", &number.to_string(), "--json", fields])?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

/// Records what pull request `pr` of `item`, in `folder`, shows: a conflict that started or cleared, the checks run
/// once its checks end (`checks`), and the head branch when a worker opened its own pull request
/// from another's branch.
fn note_pr_changes(app: &AppHandle, folder: &str, item: &QueueItem, pr: &Value, checks: &Value) -> Result<(), String> {
    let db = app.state::<Db>();
    if let Some(event) = conflict_event(pr, with_db(&db, |c| db::last_event(c, item.id, &["conflict", "conflict_cleared"]))?.as_deref()) {
        with_db(&db, |c| db::add_event(c, item.id, event, None))?;
    }
    if matches!(checks["state"].as_str(), Some("passed" | "failed")) {
        if let Err(e) = record_checks_run(app, folder, item.id, pr["headRefOid"].as_str().unwrap_or_default()) {
            eprintln!("queue: item {}: checks: {e}", item.id);
        }
    }
    if let Some(head_branch) = changed_head_branch(pr, item) {
        with_db(&db, |c| db::set_branch(c, item.id, head_branch))?;
    }
    Ok(())
}

/// Adds what `item`'s pull request `pr` (`number`, in `folder`) calls for: for an open pull request of a deklonk item
/// (the Deklonk button's), its merge into the branch it cleans once its checks pass (`merge_when_ready`), after which
/// the next poll sees it merged and archives the item.
fn add_pr_follow_ups(app: &AppHandle, folder: &str, item: &QueueItem, number: i64, pr: &Value) -> Result<(), String> {
    if merges_itself(item, pr) {
        merge_when_ready(app, folder, number, pr)?;
    }
    Ok(())
}

/// Whether `pr` is the open pull request of deklonk item `item`, which Harness merges once its checks pass, unless the
/// item's pull requests wait for the user (`no_automerge`).
fn merges_itself(item: &QueueItem, pr: &Value) -> bool {
    item.kind.as_deref() == Some("deklonk") && !item.no_automerge && pr["state"] == "OPEN"
}

/// Closes `item`'s worker in `pane` (empty for none) and archives the item.
fn archive_checked_item(app: &AppHandle, item: &QueueItem, pane: &str) -> Result<(), String> {
    if !pane.is_empty() {
        let _ = tmux::kill_pane(pane);
    }
    record_usage(app, item);
    with_db(&app.state::<Db>(), |c| db::archive_queue_item(c, item.id, false))?;
    remove_brief(app, item.id);
    CHECKED.lock().unwrap_or_else(|e| e.into_inner()).remove(&item.id);
    Ok(())
}

/// Adds to item `id`'s brief that its pull request `number` (`pr`) was closed without a merge, so a retry's worker knows.
fn note_closed_pr(app: &AppHandle, id: i64, number: i64, pr: &Value) -> Result<(), String> {
    use std::io::Write;
    let url = pr["url"].as_str().unwrap_or_default();
    let note = format!("\n\n## Earlier pull request\nPull request #{number} ({url}) was closed without being merged. Open a new pull request for this work.\n");
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(brief_path(app, id)?)
        .and_then(|mut f| f.write_all(note.as_bytes()))
        .map_err(|e| format!("Could not add the closed pull request to the ticket: {e}"))
}

/// Closes `item`'s worker in `pane` (empty for none) and records its usage; the caller moves the item on.
fn close_worker(app: &AppHandle, item: &QueueItem, pane: &str) {
    if !pane.is_empty() {
        let _ = tmux::kill_pane(pane);
        record_usage(app, item);
    }
}

/// Tells `item`'s worker that the checks (`checks`) of its pull request `pr` (`number`) failed when its
/// pane is in `live`; otherwise puts the item back in the queue for a new worker.
fn report_failure(app: &AppHandle, item: &QueueItem, number: i64, live: &std::collections::HashSet<String>, pr: &Value, checks: &Value) -> Result<(), String> {
    let head = pr["headRefOid"].as_str().unwrap_or_default();
    let failing: Vec<&str> = checks["failing"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).collect();
    let failure = prompts::fill(CHECKS_FAILED, &[("number", &number.to_string()), ("failing", &failing.join(", "))]);
    let pane = item.worker_pane.as_deref().unwrap_or_default();
    let db = app.state::<Db>();
    if live.contains(pane) {
        tmux::send_auto(pane, &[], &format!("{failure} Do not write the report again."))?;
        with_db(&db, |c| db::saw_checks(c, item.id, pr["url"].as_str().unwrap_or_default(), head))?;
    } else {
        record_usage(app, item);
        with_db(&db, |c| db::requeue_checks(c, item.id, head, &failure))?;
        nudge();
    }
    Ok(())
}

/// Merges open deklonk pull request `number` in `folder`, as `gh` gives it in `pr`, once its checks pass (or it has
/// none); a conflict goes to the front of the queue instead (`add_finishing` adds one item per pull request).
fn merge_when_ready(app: &AppHandle, folder: &str, number: i64, pr: &Value) -> Result<(), String> {
    let s = |k: &str| pr[k].as_str().unwrap_or_default();
    if pr["mergeable"] == "CONFLICTING" {
        add_finishing(app, folder, "conflict", number, s("title"), s("headRefName"), "", false)?;
    } else if matches!(pr_checks(pr)["state"].as_str(), Some("passed" | "none")) {
        merge_deklonk(app, folder, number, s("headRefOid"));
    }
    Ok(())
}

/// Merges deklonk pull request `number` in `folder` at `head`, as the Merge button does: its saved view goes, and the open
/// pull requests the merge leaves conflicting each get a conflict item. A failure is logged; the next poll tries again.
fn merge_deklonk(app: &AppHandle, folder: &str, number: i64, head: &str) {
    let merged = match crate::git::merge_pull_request(Path::new(folder), number as u32, head) {
        Ok(r) => r,
        Err(e) => return eprintln!("queue: deklonk pull request #{number}: could not merge: {e}"),
    };
    if let Err(e) = with_db(&app.state::<Db>(), |c| db::delete_pr_view(c, folder, number)) {
        eprintln!("queue: pull request #{number}: could not delete its saved view: {e}");
    }
    if let Some(note) = merged["note"].as_str().filter(|n| !n.is_empty()) {
        eprintln!("queue: deklonk pull request #{number} merged: {note}");
    }
    for c in merged["conflicts"].as_array().into_iter().flatten() {
        let (Some(n), s) = (c["number"].as_i64(), |k: &str| c[k].as_str().unwrap_or_default()) else { continue };
        if let Err(e) = add_finishing(app, folder, "conflict", n, s("title"), s("headRefName"), "", false) {
            eprintln!("queue: pull request #{n}: could not queue its conflict: {e}");
        }
    }
}

/// Records, once per head commit, the GitHub check runs on `head` of item `id`'s pull request in `folder`.
fn record_checks_run(app: &AppHandle, folder: &str, id: i64, head: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    if head.is_empty() || with_db(&db, |c| db::has_checks_run(c, id, head))? {
        return Ok(());
    }
    // `gh api`, not `gh pr checks`, which exits non-zero when a check failed.
    let api = format!("repos/{{owner}}/{{repo}}/commits/{head}/check-runs?per_page=100");
    let out = crate::git::run("gh", Path::new(folder), &["api", &api, "--jq", ".check_runs"])?;
    let runs: Vec<Value> = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    if let Some(run) = checks_run(head, &runs) {
        with_db(&db, |c| db::add_event(c, id, "checks_run", Some(&run.to_string())))?;
    }
    Ok(())
}

/// A head commit's check runs as one `{head, started, finished, passed}`: the first start, the last finish, and
/// whether every run passed. None while any run is unfinished, or with none.
fn checks_run(head: &str, runs: &[Value]) -> Option<Value> {
    let times = |k: &str| runs.iter().map(|r| r[k].as_str()).collect::<Option<Vec<_>>>();
    let (started, finished) = (times("started_at")?, times("completed_at")?);
    let passed = runs.iter().all(|r| matches!(r["conclusion"].as_str(), Some("success" | "neutral" | "skipped")));
    Some(serde_json::json!({ "head": head, "started": started.iter().min()?, "finished": finished.iter().max()?, "passed": passed }))
}

/// Starts a worker for a queued item: `claude` with the item's persona and model, in the project's main folder, in a
/// tmux session of its own on the project's account. Its fixed instructions go in a file passed as the system prompt;
/// what varies (the working tree, the item and its brief) is its first message.
/// Starts item `id`'s worker, or leaves it queued, waiting for a working tree (`take_slot`); `now`: "do it now".
fn start_worker(app: &AppHandle, projects: &[db::Project], id: i64, now: bool) -> Result<(), String> {
    let _starting = STARTING.lock().unwrap_or_else(|e| e.into_inner());
    let db = app.state::<Db>();
    let mut item = with_db(&db, |c| db::queue_item(c, id))?;
    // Another start got here first.
    if item.state != "queued" {
        return Ok(());
    }
    if item.kind.as_deref() == Some("merged") {
        return Err("Harness cleans up after a merged pull request itself; this item has nothing to run.".into());
    }
    let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This item's project no longer exists.")?;
    let name = name_agent(&db, id)?;
    item.agent_name = Some(name.clone());
    let folder = main_folder(app, project)?;
    let data = data_dir(app)?;
    let account = with_db(&db, |c| accounts::pick(c, project.choice(), &crate::commands::settings::usage_dir(app)?))?;
    let login = accounts::login(&db, &account)?;

    // A started item keeps its branch, so a worker that starts again continues the last one's work in whichever slot is
    // free.
    let branch = match item.branch.clone() {
        Some(b) => b,
        None => free_branch(Path::new(item.pr_folder.as_deref().unwrap_or(&folder)), &branch_base(&item)),
    };
    let repo = item.pr_folder.as_deref().unwrap_or(&folder);
    // A conflict is resolved in the working tree its pull request was built in; a slot is taken only for those with none.
    let prs = if item.kind.as_deref() == Some("conflict") && !item.merged_prs.is_empty() { own_trees(app, &item, repo)? } else { Vec::new() };
    let shared = prs.iter().find(|pr| pr.worktree.is_none()).map_or(&branch, |pr| &pr.branch);
    // An item started before slots keeps the branch-named working tree it has until it finishes.
    let legacy = item.worktree.clone().filter(|w| !crate::git::is_slot(Path::new(w)) && Path::new(w).join(".git").exists());
    let resumed = legacy.is_some();
    let worktree = match kept_worktree(legacy, &prs) {
        Some(w) => w,
        None => match take_slot(app, repo, &item, shared, now)? {
            crate::git::Take::Got(slot) => slot.to_string_lossy().into_owned(),
            crate::git::Take::Wait(_) => return Ok(()),
        },
    };
    let report = report_path(app, id)?;
    std::fs::create_dir_all(report.parent().unwrap_or(&data)).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&report);

    // The rules from Settings, then the project's, then the secrets rules and the worker's own.
    let global = with_db(&db, crate::commands::settings::read_settings)?.rules;
    let rules = [global.trim(), crate::commands::terminals::worker_rules(app, project)?.trim(), tmux::secrets_rules().trim(), queue_link_rules().trim(), WORKER_RULES, worker_tick_rules().trim(), worker_cleanup_rules(item.model.as_deref()).trim(), crate::names::rule(&name).trim()].iter().filter(|r| !r.is_empty()).copied().collect::<Vec<_>>().join("\n\n");
    let rules = tmux::write_rules(&data, &format!("worker-rules-{id}.md"), &format!("{rules}\n"))?.ok_or("The worker has no rules.")?;
    let prompt = worker_prompt(&item, &folder, &branch, &worktree, &report, resumed, &brief(app, id));
    let prompts = data.join("queue-prompts");
    std::fs::create_dir_all(&prompts).map_err(|e| e.to_string())?;
    let prompt_file = prompts.join(format!("{id}.md"));
    let json = json_agents(app)?;
    if !json {
        std::fs::write(&prompt_file, &prompt).map_err(|e| e.to_string())?;
    }

    let session_id = uuid::Uuid::new_v4().to_string();
    let model = item.model.as_deref().filter(|m| tmux::MODELS.contains(m));
    let command = claude_command(app, &session_id, &rules, item.persona.as_deref(), model, false)? + &command_tail((!json).then_some(prompt_file.as_path()), &worktree, &prs);

    save_launch(&data, id, &command)?;
    let pane = start_session(app, json, &format!("queue-item-{id}"), &folder, &login, &command, &prompt)?;
    if !with_db(&db, |c| db::start_work(c, id, &pane, &session_id, &branch, &worktree))? {
        // The item left the queue (deleted, put on hold) while its worker started.
        let _ = tmux::kill_pane(&pane);
        remove_worker_files(app, id);
        return Ok(());
    }
    with_db(&db, |c| db::set_agent_session(c, &name, &session_id))
}

/// The name of task `id`'s agent: the one it has, else an unused adjective-animal pair from a random place in the lists.
fn name_agent(db: &Db, id: i64) -> Result<String, String> {
    with_db(db, |c| db::name_agent(c, id, uuid::Uuid::new_v4().as_u128() as usize))
}

/// The branch name a new worker for `item` starts from, before `free_branch` makes it unique: a slug of the item's name,
/// else its description, else its text, cut to 48 characters, with no trailing hyphen.
fn branch_base(item: &QueueItem) -> String {
    let name = [item.name.as_deref(), item.description.as_deref()].into_iter().flatten().find(|n| !n.trim().is_empty());
    let mut branch = tmux::slug(name.unwrap_or(&item.text));
    branch.truncate(branch.char_indices().nth(48).map_or(branch.len(), |(i, _)| i));
    branch.trim_end_matches('-').to_string()
}

/// The working tree a worker keeps instead of taking a slot: `legacy`, a branch-named tree from before slots, else the
/// tree its first pull request was built in when every one of `prs` has one. None when it needs a slot.
fn kept_worktree(legacy: Option<String>, prs: &[db::MergedPr]) -> Option<String> {
    legacy.or_else(|| prs.first().and_then(|pr| pr.worktree.clone()).filter(|_| prs.iter().all(|pr| pr.worktree.is_some())))
}

/// The first message of `item`'s worker, starting with `tmux::HORSE` because Harness writes it: where it works, whether
/// it resumes an earlier worker's tree, the open pull request it works on and the checks that failed there, then
/// `brief`, the item's own text and its images.
fn worker_prompt(item: &QueueItem, folder: &str, branch: &str, worktree: &str, report: &Path, resumed: bool, brief: &str) -> String {
    let id = item.id;
    let mut prompt = format!("{}Main checkout: {folder}\nItem number: {id}\nBranch: {branch}\nWorking tree: {worktree}\nReport file: {}\n", tmux::HORSE, report.display());
    if resumed {
        prompt.push_str("\nAn earlier worker on this item left the working tree; continue its work there.\n");
    }
    // Here, not only in the brief: a triager's rewrite can drop it, and a pull request into the branch is squash-merged,
    // which loses a merge of the base branch and brings its conflicts back.
    if let (Some("checks" | "conflict" | "change"), Some(n)) = (item.kind.as_deref(), item.pr_number) {
        prompt.push_str(&format!("\nThis item works on open pull request #{n}. Commit on top of `origin/{branch}` and push with `git push origin HEAD:{branch}`. Make no other branch and open no new pull request; report `done` with #{n}.\n"));
    }
    if let Some(failure) = &item.pr_failure {
        prompt.push_str(&format!("\nThis item's pull request is open, and its checks failed after the last worker stopped. {failure}\nOnce pushed, report `done` with the number again.\n"));
    }
    prompt.push_str(&format!(
        "\nThe brief:\n\nDescription: {}\nSize: {}\n\n{}\n\nThe item as the user wrote it:\n\n{}\n",
        item.description.as_deref().unwrap_or_default(),
        item.size.as_deref().unwrap_or_default(),
        brief.trim(),
        item.text.trim()
    ));
    if !item.images.is_empty() {
        prompt.push_str("\nImages that come with it; Read each one:\n");
        item.images.iter().for_each(|i| prompt.push_str(&format!("- {i}\n")));
    }
    prompt
}

/// What follows `claude`'s own arguments in a worker's command: the prompt file, read then removed (`prompt_file`, None
/// when the prompt goes in as JSON), then `--add-dir` with `worktree` and the other trees of `prs`.
fn command_tail(prompt_file: Option<&Path>, worktree: &str, prs: &[db::MergedPr]) -> String {
    let mut tail = String::new();
    // The prompt file is removed once read; `--add-dir` takes every word after it, so it comes last.
    if let Some(f) = prompt_file {
        tail += &format!(" \"$(cat {f} && rm {f})\"", f = tmux::shell_quote(&f.to_string_lossy()));
    }
    tail += &format!(" --add-dir {}", tmux::shell_quote(worktree));
    for w in prs.iter().filter_map(|pr| pr.worktree.as_deref()).filter(|w| *w != worktree) {
        tail += &format!(" {}", tmux::shell_quote(w));
    }
    tail
}

/// The pull requests of `conflict` item `item` in the repository at `folder`, each with the working tree an earlier item
/// built it in (`worktree`) when that tree still has its branch checked out and nothing uncommitted. Saves them on the
/// item, so no other item takes those trees while it lives (`held_by_another`), and its brief, which names them.
fn own_trees(app: &AppHandle, item: &QueueItem, folder: &str) -> Result<Vec<db::MergedPr>, String> {
    let db = app.state::<Db>();
    let mut prs = item.merged_prs.clone();
    for pr in &mut prs {
        pr.worktree = pr_tree(app, folder, pr, item.id)?;
    }
    with_db(&db, |c| db::update_merged_item(c, item.id, &item.text, item.description.as_deref().unwrap_or(&item.text), &prs))?;
    std::fs::write(brief_path(app, item.id)?, conflict_brief(&prs)).map_err(|e| format!("Could not save the ticket: {e}"))?;
    Ok(prs)
}

/// The working tree an item other than `id` built pull request `pr` of the repository at `folder` in, when it still
/// has the pull request's branch checked out and nothing uncommitted.
fn pr_tree(app: &AppHandle, folder: &str, pr: &db::MergedPr, id: i64) -> Result<Option<String>, String> {
    let trees = with_db(&app.state::<Db>(), |c| db::pr_worktrees(c, folder, pr.number, &pr.branch, id))?;
    Ok(trees.into_iter().find(|w| crate::git::on_branch(Path::new(w), &pr.branch)))
}

/// `base`, or else `base-2`, `base-3` and so on: the first name that is no branch in the repository at `folder` nor on
/// its GitHub remote, so a new item never picks up another item's branch.
// shortcut: a remote that cannot be reached counts as having no such branch; the push then fails and the worker reports it.
fn free_branch(folder: &Path, base: &str) -> String {
    let git = |args: &[&str]| crate::git::run("git", folder, args);
    let taken = |b: &str| {
        let r = format!("refs/heads/{b}");
        git(&["rev-parse", "--verify", "--quiet", &r]).is_ok() || git(&["ls-remote", "--heads", "origin", &r]).is_ok_and(|o| !o.trim().is_empty())
    };
    std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base}-{n}"))).find(|b| !taken(b)).unwrap_or_default()
}

/// Whether Settings say new workers and conversations run without a terminal (agent.rs).
fn json_agents(app: &AppHandle) -> Result<bool, String> {
    Ok(with_db(&app.state::<Db>(), crate::commands::settings::read_settings)?.agent_mode == "json")
}

/// Starts `command` (`exec claude …`) as session `name`: with `json`, as a `claude -p` agent whose first message is
/// `prompt`, replacing one of that name still running; otherwise in tmux, where `command` carries the prompt itself.
fn start_session(app: &AppHandle, json: bool, name: &str, folder: &str, login: &accounts::Login, command: &str, prompt: &str) -> Result<String, String> {
    if !json {
        return tmux::start_worker(name, folder, login, command);
    }
    let handle = format!("{}{name}", crate::agent::PREFIX);
    crate::agent::stop(&handle)?;
    // Before the start, so the new process's first lines are read.
    with_db(&app.state::<Db>(), |c| crate::agent::reset(c, &handle))?;
    crate::agent::start(name, folder, login, command, Some(prompt))
}

/// Takes a slot of the workers' pool for item `item` (`take_slot_for`) and checks `branch` out there: detached at
/// GitHub's tip for a pull request's follow-up, which may find the branch checked out elsewhere. Records the slot on the
/// item before the pool lets go, or why it waits for one. `now`: a "do it now" start, which may grow the pool. Call it
/// holding `STARTING`.
fn take_slot(app: &AppHandle, folder: &str, item: &QueueItem, branch: &str, now: bool) -> Result<crate::git::Take, String> {
    let db = app.state::<Db>();
    let checkout = worker_checkout(item, branch);
    let size = with_db(&db, worker_pool_size)?;
    let hooks = SlotHooks {
        items: &|| with_db(&db, db::all_queue_items),
        hold: &|slot| with_db(&db, |c| db::set_worktree(c, item.id, Some(slot))),
        took: &|id, slot| with_db(&db, |c| db::take_tree(c, id, slot)),
    };
    let take = take_slot_for(&home(app)?, folder, item, checkout, size, false, now, &hooks)?;
    if let crate::git::Take::Wait(reason) = &take {
        with_db(&db, |c| db::set_waiting(c, item.id, Some(reason)))?;
    }
    Ok(take)
}

/// How `item`'s worker has `branch` checked out: detached at GitHub's tip for follow-up work on a pull request, which
/// may have its branch checked out in another working tree; else as a branch of its own.
pub fn worker_checkout<'a>(item: &QueueItem, branch: &'a str) -> crate::git::Checkout<'a> {
    if matches!(item.kind.as_deref(), Some("checks" | "conflict" | "change" | "deklonk")) {
        crate::git::Checkout::Detached(branch)
    } else {
        crate::git::Checkout::Branch(branch)
    }
}

/// Takes a slot for the repository at `folder` (git.rs `take_slot`) for `item`, named for its agent: from the workers'
/// pool, or the conversations' when `conversation` (main.rs `harness worktree`), which keeps `size` slots. `grow`: a
/// "do it now" start. A conversation or a growing take reads the disk first and, when it is below `LOW_DISK`, removes
/// the ignored files of every free slot (git.rs `clean_pools`) before it decides. A slot is held while another item
/// that is queued, at work, waiting on its checks, in review or talking has it (`hooks.items`, read inside the pool's
/// lock). When every slot of the workers' pool is held, the tree of the worker idle longest goes to `item`
/// (`take_idle_tree`).
#[allow(clippy::too_many_arguments)]
pub fn take_slot_for(home: &Path, folder: &str, item: &QueueItem, checkout: crate::git::Checkout, size: usize, conversation: bool, grow: bool, hooks: &SlotHooks) -> Result<crate::git::Take, String> {
    let held = |p: &Path| match (hooks.items)() {
        Ok(items) => holder(&items, item.id, p),
        Err(e) => Some(format!("a queue Harness could not read ({e})")),
    };
    let mut free = if conversation || grow { crate::git::free_space(home) } else { None };
    if free.is_some_and(|f| f < crate::git::LOW_DISK) {
        free = clean_pools(home, &held).1;
    }
    let root = if conversation { crate::git::conversation_pool(home) } else { crate::git::worker_pool(home) };
    let need = crate::git::Need { size, grow, disk: conversation, free, agent: item.agent_name.as_deref() };
    let take = || crate::git::take_slot(Path::new(folder), &root, checkout, need, &held, &|p| (hooks.hold)(&p.to_string_lossy()));
    match take()? {
        crate::git::Take::Wait(reason) if !conversation => match take_idle_tree(&root, &home.join(".claude"), size, item.id, hooks)? {
            Ok(()) => take(),
            Err(kept) => Ok(crate::git::Take::Wait(format!("{reason}{kept}"))),
        },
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

/// Takes the tree of the worker of pool `root` (keeping `size` slots) idle longest (`idle_longest`) for item `id`:
/// git.rs `release_slot` stashes its uncommitted files and refuses while a program runs in it. A worker whose session
/// under `claude` is mid-turn, or whose turn cannot be read, keeps its tree (`worker_in_turn`). Ok(Err) says why no
/// tree came free, as words to add to the reason the take waits.
fn take_idle_tree(root: &Path, claude: &Path, size: usize, id: i64, hooks: &SlotHooks) -> Result<Result<(), String>, String> {
    let items = (hooks.items)()?;
    let Some((owner, slot)) = idle_longest(&items, id, root, &|i| worker_in_turn(claude, i)) else { return Ok(Err(String::new())) };
    let in_use = crate::git::process_folders().map_or(true, |f| crate::git::runs_in(&f, Path::new(slot)));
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
    let (Some(s), Some(w)) = (item.worker_session_id.as_deref(), item.worktree.as_deref()) else { return true };
    sessions::in_turn(&sessions::session_dir(claude, w, s), s)
}

/// The item other than `id` whose worker has been idle longest in a slot of pool `root`, and that slot: waiting on its
/// checks or in review and not mid-turn (`in_turn`), the least recently changed first.
fn idle_longest<'a>(items: &'a [QueueItem], id: i64, root: &Path, in_turn: &dyn Fn(&QueueItem) -> bool) -> Option<(i64, &'a str)> {
    let in_pool = |w: &str| crate::git::is_slot(Path::new(w)) && Path::new(w).parent().is_some_and(|p| crate::git::real(p) == crate::git::real(root));
    items
        .iter()
        .filter(|i| i.id != id && matches!(i.state.as_str(), "checks" | "review"))
        .filter_map(|i| i.worktree.as_deref().filter(|w| in_pool(w)).map(|w| (i, w)))
        .filter(|(i, _)| !in_turn(i))
        .min_by(|(a, _), (b, _)| a.updated_at.cmp(&b.updated_at))
        .map(|(i, w)| (i.id, w))
}

/// Removes the ignored files of every free slot of both pools (git.rs `clean_pools`); returns the free space before
/// and after.
fn clean_pools(home: &Path, held: &dyn Fn(&Path) -> Option<String>) -> (Option<u64>, Option<u64>) {
    crate::git::clean_pools(&[crate::git::worker_pool(home), crate::git::conversation_pool(home)], held)
}

/// Removes the slots that are not to stay in both pools, and the old pools of one repository each (git.rs
/// `sweep_pools`); a slot is held as in `take_slot_for`. Items that are done and still point at a removed slot hold
/// none after. Run at start-up and every half hour.
pub fn sweep_pools(app: &AppHandle) {
    let db = app.state::<Db>();
    let Ok(home) = home(app) else { return };
    let held = |p: &Path| match with_db(&db, db::all_queue_items) {
        Ok(items) => holder(&items, -1, p),
        Err(e) => Some(e),
    };
    let Ok((workers, conversations)) = with_db(&db, |c| Ok((worker_pool_size(c)?, conversation_pool_size(c)?))) else { return };
    for (root, size) in [(crate::git::worker_pool(&home), workers), (crate::git::conversation_pool(&home), conversations)] {
        crate::git::sweep_pools(&root, size, &held).iter().for_each(|l| eprintln!("{l}"));
    }
    forget_removed_slots(&db);
}

/// Clears the working tree of each item that held a slot that is now gone (see `removed_slot_holders`).
fn forget_removed_slots(db: &Db) {
    let items = with_db(db, db::all_queue_items).unwrap_or_default();
    for id in removed_slot_holders(&items) {
        let _ = with_db(db, |c| db::set_worktree(c, id, None));
    }
}

/// The ids of the items in `items` that are not queued, at work, waiting on checks, in review or talking and whose working tree
/// is a slot that no longer exists.
fn removed_slot_holders(items: &[QueueItem]) -> Vec<i64> {
    let gone = |w: &str| crate::git::is_slot(Path::new(w)) && !Path::new(w).exists();
    items.iter().filter(|i| !matches!(i.state.as_str(), "queued" | "working" | "checks" | "review" | "talking") && i.worktree.as_deref().is_some_and(gone)).map(|i| i.id).collect()
}

/// Which item other than `id` that is queued, at work, waiting on its checks, in review or talking, and not archived (its
/// worker is closed then), holds the working tree `path` (its own, or one a `conflict` item resolves a pull request's
/// conflicts in), as `T<number> <name>`. A slot is held under its name from before slots were named for agents too
/// (git.rs `same_slot`).
fn holder(items: &[QueueItem], id: i64, path: &Path) -> Option<String> {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let held = |w: &str| real(Path::new(w)) == real(path) || crate::git::same_slot(Path::new(w), path);
    let i = items.iter().find(|i| {
        i.id != id
            && i.archived_at.is_none()
            && matches!(i.state.as_str(), "queued" | "working" | "checks" | "review" | "talking")
            && (i.worktree.as_deref().is_some_and(held) || i.merged_prs.iter().filter_map(|pr| pr.worktree.as_deref()).any(held))
    })?;
    let name = i.name.as_deref().or(i.description.as_deref()).unwrap_or(&i.text);
    Some(format!("T{} {}", i.id, name.chars().take(40).collect::<String>().trim()))
}

/// Gives back `item`'s working tree when it is a slot of a pool (`release_slot`).
pub fn give_back_slot(app: &AppHandle, item: &QueueItem) -> Result<(), String> {
    match item.worktree.as_deref().filter(|w| crate::git::is_slot(Path::new(w))) {
        Some(slot) => release_slot(app, item, slot),
        None => Ok(()),
    }
}

/// Gives back the slot `slot` of item `item`, moved out of its checks by hand, when git.rs `release_slot` allows: no
/// program runs in it and its commits are on a branch (uncommitted files are stashed). The item then holds none.
fn release_slot(app: &AppHandle, item: &QueueItem, slot: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    let in_use = crate::git::process_folders().map_or(true, |f| crate::git::runs_in(&f, Path::new(slot)));
    let root = crate::git::worker_pool(&home(app)?);
    let size = with_db(&db, worker_pool_size)?;
    match crate::git::release_slot(&root, size, Path::new(slot), in_use) {
        Ok(()) => {
            with_db(&db, |c| db::set_worktree(c, item.id, None))?;
            // A waiting item can take it now.
            nudge();
        }
        Err(e) => eprintln!("queue: item {}: kept {slot}: {e}", item.id),
    }
    Ok(())
}

/// The items to try to start, in the order they get a free slot: those that have waited for one longest first, then
/// the rest in `ids`' order. `forced` ("do it now") items that still wait are tried too.
fn oldest_first(ids: &[i64], forced: &[i64], items: &[QueueItem]) -> Vec<i64> {
    let since = |id: &i64| items.iter().find(|i| i.id == *id).and_then(|i| i.waiting_since).unwrap_or(i64::MAX);
    let mut all: Vec<i64> = forced.iter().filter(|f| !ids.contains(f)).chain(ids).copied().collect();
    all.sort_by_key(since);
    all
}

/// Whether conversation `id` may take a slot now: no other conversation has waited for one longer (`waiting_since`).
// shortcut: a conversation whose `harness worktree` was stopped keeps its place for `ABANDONED` seconds and blocks the
// others that long; give waiters a heartbeat if that hurts.
pub fn conversations_turn(items: &[QueueItem], id: i64, now: i64) -> bool {
    const ABANDONED: i64 = 30 * 60;
    let mine = items.iter().find(|i| i.id == id).and_then(|i| i.waiting_since).unwrap_or(now);
    !items.iter().any(|i| i.id != id && i.state == "talking" && i.waiting_since.is_some_and(|s| s < mine && now - s < ABANDONED))
}

/// The rule a worker on Fable gets after its own: how to add items to the queue when its item asks for that
/// (`harness queue cleanup`, main.rs `queue_cleanup`). Empty on any other model, which that command refuses.
fn worker_cleanup_rules(model: Option<&str>) -> String {
    if model != Some("fable") {
        return String::new();
    }
    prompts::fill(prompts::text(include_str!("../../prompts/worker-cleanup.md")), &[("harness", &prompts::harness())])
}

/// The rule every worker gets after its own: how to tick a box of its item's checklist (main.rs `item_tick`).
fn worker_tick_rules() -> String {
    prompts::fill(prompts::text(include_str!("../../prompts/worker-tick.md")), &[("harness", &prompts::harness())])
}

/// The box lines (`- [ ] …`, `- [x] …`) of a brief: each one's line index, whether it is ticked, and its text.
fn boxes(brief: &str) -> impl Iterator<Item = (usize, bool, &str)> {
    brief.split_inclusive('\n').enumerate().filter_map(|(i, l)| {
        let l = l.trim_start();
        let (ticked, text) = match l.strip_prefix("- [ ]") {
            Some(t) => (false, t),
            None => (true, l.strip_prefix("- [x]").or_else(|| l.strip_prefix("- [X]"))?),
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
    let found: Vec<_> = if exact.is_empty() { open.iter().filter(|b| b.2.contains(text)).collect() } else { exact };
    match found.as_slice() {
        [b] => {
            let mut out = lines.iter().map(|l| l.to_string()).collect::<Vec<_>>();
            out[b.0] = out[b.0].replacen("- [ ]", "- [x]", 1);
            Ok(out.concat())
        }
        [] if boxes.iter().any(|b| b.1 && b.2.contains(text)) => Err(format!("The box \"{text}\" is ticked already.")),
        [] => Err(format!("No unticked box matches \"{text}\".")),
        _ => Err(format!(
            "{} unticked boxes match \"{text}\"; give more of the text: {}",
            found.len(),
            found.iter().map(|b| format!("\"{}\"", b.2)).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// The first message a worker restarted mid-work by `move_off_limits` gets.
const CONTINUE: &str = prompts::text(include_str!("../../prompts/messages/continue.md"));

/// Moves each running worker and conversation of a project on Automatic off an account at its switch threshold, to the
/// one `accounts::pick` gives: restarts its Claude in the same pane, resuming the same session. Run every minute (main.rs
/// `watch_usage`). A session stays when every account is at its threshold, so it moves once per threshold reached.
pub fn move_off_limits(app: &AppHandle) -> Result<(), String> {
    let db = app.state::<Db>();
    let usage = crate::commands::settings::usage_dir(app)?;
    let now = crate::usage::now();
    let thresholds = with_db(&db, accounts::thresholds)?;
    let at_threshold = |a: &str| crate::usage::limited_until(&usage, a, now, thresholds.of(a)).is_some();
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    for item in with_db(&db, db::all_queue_items)? {
        let (Some(pane), Some(session_id)) = (item.worker_pane.as_deref(), item.worker_session_id.as_deref()) else { continue };
        let on_auto = projects.iter().any(|p| p.id == item.project_id && p.automatic);
        // A conversation's first seconds belong to `watch_start`.
        let starting = STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).contains(&item.id) || switching(item.id);
        if !on_auto || starting || !matches!(item.state.as_str(), "working" | "checks" | "talking") {
            continue;
        }
        let Some(current) = pane_account(pane) else { continue };
        let next = with_db(&db, |c| accounts::pick(c, Some(accounts::AUTO), &usage))?;
        if !moves_off_limit(on_auto, at_threshold(&current), at_threshold(&next)) {
            continue;
        }
        match resume(app, &projects, &item, pane, session_id, &next, None) {
            // Moved: its stop at the limit is dealt with.
            Ok(()) => crate::usage::clear_stop(&usage, session_id),
            Err(e) => eprintln!("queue: item {}: could not move it to {next}: {e}", item.id),
        }
    }
    Ok(())
}

/// The account the agent in `pane` (a tmux pane or a `json:` agent) runs on, the main login when none was given;
/// None when its tmux pane is gone.
pub(crate) fn pane_account(pane: &str) -> Option<String> {
    let current = if crate::agent::is_json(pane) { crate::agent::account(pane) } else { tmux::account(&tmux::pane_session(pane)?) };
    Some(current.unwrap_or_else(|| accounts::MAIN.into()))
}

/// Whether `move_off_limits` moves an agent to another account: its project is on Automatic (`on_auto`), its account is
/// at its switch threshold (`limited`), and the account Automatic would pick is not (`next_limited`).
pub(crate) fn moves_off_limit(on_auto: bool, limited: bool, next_limited: bool) -> bool {
    on_auto && limited && !next_limited
}

/// Whether the agent in `pane`, of a project on Automatic when `on_auto`, is one `move_off_limits` moves (or is moving)
/// off its switch threshold.
fn can_move(app: &AppHandle, usage: &Path, on_auto: bool, pane: &str) -> bool {
    if !on_auto {
        return false;
    }
    let now = crate::usage::now();
    let Ok(thresholds) = with_db(&app.state::<Db>(), accounts::thresholds) else { return false };
    let at_threshold = |a: &str| crate::usage::limited_until(usage, a, now, thresholds.of(a)).is_some();
    let Some(current) = pane_account(pane) else { return false };
    let next = with_db(&app.state::<Db>(), |c| accounts::pick(c, Some(accounts::AUTO), usage));
    next.is_ok_and(|next| moves_off_limit(on_auto, at_threshold(&current), at_threshold(&next)))
}

/// Starts `item`'s session `session_id` again with `--resume` on `account`, in its tmux pane `pane` or as its `json:`
/// agent. A worker cut off mid-work is told to go on; `note`, given only for an agent without a terminal, is said instead.
fn resume(app: &AppHandle, projects: &[db::Project], item: &QueueItem, pane: &str, session_id: &str, account: &str, note: Option<Option<&str>>) -> Result<(), String> {
    let login = accounts::login(&app.state::<Db>(), account)?;
    let mut command = resume_command(app, item, session_id)?;
    // Only a worker cut off mid-work is told to go on; one waiting for its checks or for the user waits on.
    let go_on = item.state == "working" && !report_path(app, item.id)?.exists();
    let json = crate::agent::is_json(pane);
    if go_on && !json {
        command += &format!(" {}", tmux::shell_quote(CONTINUE));
    }
    save_launch(&data_dir(app)?, item.id, &command)?;
    if !json {
        let session = tmux::pane_session(pane).ok_or("Its tmux pane is gone.")?;
        return tmux::restart(&session, pane, &login, &command);
    }
    let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This item's project no longer exists.")?;
    let first = note.unwrap_or(go_on.then_some(CONTINUE));
    crate::agent::stop(pane)?;
    with_db(&app.state::<Db>(), |c| crate::agent::reset(c, pane))?;
    let name = pane.strip_prefix(crate::agent::PREFIX).unwrap_or(pane);
    crate::agent::start(name, &main_folder(app, project)?, &login, &command, first).map(drop)
}

/// The `claude --resume` command that goes on with `item`'s session `session_id`, before any first message.
fn resume_command(app: &AppHandle, item: &QueueItem, session_id: &str) -> Result<String, String> {
    let rules = data_dir(app)?.join(format!("worker-rules-{}.md", item.id));
    let model = item.model.as_deref().filter(|m| tmux::MODELS.contains(m));
    let mut command = claude_command(app, session_id, &rules, item.persona.as_deref(), model, item.state == "talking")?.replacen("--session-id", "--resume", 1);
    let own = item.merged_prs.iter().filter_map(|pr| pr.worktree.as_deref());
    let trees: Vec<&str> = item.worktree.as_deref().into_iter().chain(own).filter(|w| !w.is_empty()).collect();
    if !trees.is_empty() {
        command += &format!(" --add-dir {}", trees.iter().map(|w| tmux::shell_quote(w)).collect::<Vec<_>>().join(" "));
    }
    Ok(command)
}

/// When each item's JSON agent was last started again by `restart_agents`.
static RESTARTED: LazyLock<Mutex<HashMap<i64, Instant>>> = LazyLock::new(Default::default);

/// How long after a restart an agent that dies again is left dead, so the usual checks end it (`check_worker`,
/// `step`'s ended conversation) rather than it restarting every few seconds.
const RESTART_AGAIN: Duration = Duration::from_secs(60);

/// Starts again each worker and conversation whose agent without a terminal has died (a Mac sleep, a crash, a quit),
/// resuming its session on the account it ran on; one cut off mid-turn is told so. Called on every `step`.
fn restart_agents(app: &AppHandle) {
    let db = app.state::<Db>();
    let (Ok(projects), Ok(items)) = (with_db(&db, |c| db::list_projects(c, false)), with_db(&db, db::all_queue_items)) else { return };
    let now = Instant::now();
    for item in items.iter().filter(|i| matches!(i.state.as_str(), "working" | "checks" | "talking")) {
        let (Some(pane), Some(session_id)) = (item.worker_pane.as_deref(), item.worker_session_id.as_deref()) else { continue };
        // One that ended on a full disk would end again; `restart_disk_stopped` starts it once there is room.
        if !crate::agent::is_json(pane) || crate::agent::alive(pane) || switching(item.id) || disk_low() {
            continue;
        }
        // A conversation's first seconds belong to `watch_start`; a worker that wrote its report is done.
        let starting = STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).contains(&item.id);
        if starting || item.state == "working" && report_path(app, item.id).is_ok_and(|p| p.exists()) {
            continue;
        }
        let mut restarted = RESTARTED.lock().unwrap_or_else(|e| e.into_inner());
        if restarted.get(&item.id).is_some_and(|t| now.duration_since(*t) < RESTART_AGAIN) {
            continue;
        }
        // Read again: the user may have ended it since the list was read.
        if with_db(&db, |c| db::queue_item(c, item.id)).ok().and_then(|i| i.worker_pane).as_deref() != Some(pane) {
            continue;
        }
        restarted.insert(item.id, now);
        let account = crate::agent::account(pane).unwrap_or_else(|| accounts::MAIN.into());
        let note = (!crate::agent::ended(pane)).then_some(CUT_OFF);
        if let Err(e) = resume(app, &projects, item, pane, session_id, &account, Some(note)) {
            eprintln!("queue: item {}: could not start its agent again: {e}", item.id);
        }
    }
}

/// What `deliver_messages` does with a message left for an item's agent.
#[derive(Debug, PartialEq)]
enum Delivery<'a> {
    /// Types it into the agent's pane (a tmux pane or a `json:` agent).
    Post(&'a str),
    /// Keeps it for a later step: the agent is starting, switching, or not running yet.
    Wait,
    /// Deletes it: there is no such item, or its agent has ended.
    Drop,
}

/// Whether item `item` runs an agent that may be sent a message: a conversation, or a queue worker that has not ended.
fn runs_agent(item: &QueueItem) -> bool {
    item.archived_at.is_none() && matches!(item.state.as_str(), "talking" | "working" | "checks")
}

/// What to do with a message for item `item` (None when the item is gone), given the panes and agents that run
/// (`live`), whether the queue leaves the item alone for now (`settling`: `left_alone`), and whether Harness wrote the
/// message (`harness`): only those go to a queue worker; one from `harness message` goes to a conversation alone. An
/// agent that died is not live until `restart_agents`, which runs first in every `step`, has resumed it; the message
/// waits until then. A worker with no pane has ended; a conversation with none is starting.
fn delivery<'a>(item: Option<&'a QueueItem>, live: &HashSet<String>, settling: bool, harness: bool) -> Delivery<'a> {
    let Some(item) = item.filter(|i| runs_agent(i) && (harness || i.state == "talking")) else { return Delivery::Drop };
    match item.worker_pane.as_deref() {
        Some(pane) if live.contains(pane) && !settling => Delivery::Post(pane),
        None if item.state != "talking" => Delivery::Drop,
        _ => Delivery::Wait,
    }
}

/// Posts each message left for an item's agent into it: one `harness message` left for a conversation (main.rs) as the
/// user's own message, the way the app sends one typed in it, without Harness's horse; one Harness wrote
/// (`announce_commands`) after the horse. A message that cannot be posted yet, or whose posting failed, stays for the
/// next step; one for an agent that has ended is dropped.
fn deliver_messages(app: &AppHandle, live: &HashSet<String>) -> Result<(), String> {
    let db = app.state::<Db>();
    for message in with_db(&db, db::pending_messages)? {
        let item = with_db(&db, |c| db::queue_item(c, message.item_id)).ok();
        let settling = item.as_ref().is_some_and(|i| left_alone(app, i));
        match delivery(item.as_ref(), live, settling, message.harness) {
            Delivery::Wait => continue,
            Delivery::Post(pane) => {
                let send = if message.harness { tmux::send_auto } else { tmux::send };
                if let Err(e) = send(pane, &[], &message.text) {
                    eprintln!("queue: item {}: could not post the message left for it: {e}", message.item_id);
                    continue;
                }
            }
            Delivery::Drop => eprintln!("queue: item {} has no running agent; dropped the message left for it.", message.item_id),
        }
        with_db(&db, |c| db::remove_pending_message(c, message.id))?;
    }
    Ok(())
}

const NEW_COMMANDS: &str = prompts::text(include_str!("../../prompts/messages/new-commands.md"));

/// At start-up: tells every agent still running from before the app started (`runs_agent`, with a pane) about the
/// `harness` commands in `commands` that agents have not been told about (update.rs `announced_commands`), with a
/// message `deliver_messages` posts once the agent is live. Agents started from now on have them in their rules. On a
/// first run it only records `commands` as told. `harness` is how the message writes the Harness command
/// (prompts.rs `harness`).
pub fn announce_commands(conn: &rusqlite::Connection, commands: &[crate::HarnessCommand], harness: &str) -> Result<(), String> {
    let names: Vec<&str> = commands.iter().map(|c| c.name).collect();
    let Some(told) = crate::update::announced_commands(conn)? else {
        crate::update::set_announced_commands(conn, &names)?;
        return Ok(());
    };
    let new: Vec<&crate::HarnessCommand> = commands.iter().filter(|c| !told.iter().any(|t| t == c.name)).collect();
    if !new.is_empty() {
        let text = new_commands_message(&new, harness);
        for item in db::all_queue_items(conn)?.iter().filter(|i| runs_agent(i) && i.worker_pane.is_some()) {
            db::add_pending_message(conn, item.id, &text, true)?;
        }
    }
    // Only the current names: a command a downgrade took away is told about again when an upgrade brings it back.
    if told != names {
        crate::update::set_announced_commands(conn, &names)?;
    }
    Ok(())
}

/// The message telling an agent about commands `new`: each one's usage, after `harness`, and what it does.
fn new_commands_message(new: &[&crate::HarnessCommand], harness: &str) -> String {
    let lines: Vec<String> = new.iter().map(|c| format!("- `{harness} {}`: {}", c.usage, c.about)).collect();
    prompts::fill(NEW_COMMANDS, &[("commands", &lines.join("\n"))])
}

/// Whether the disk had less than `LOW_DISK` free at the last `watch_disk`, and when it last cleaned the free slots.
static DISK: Mutex<(bool, Option<Instant>)> = Mutex::new((false, None));

/// How often `watch_disk` cleans the free slots while the disk stays low.
const CLEAN_EVERY: Duration = Duration::from_secs(5 * 60);

fn disk_low() -> bool {
    DISK.lock().unwrap_or_else(|e| e.into_inner()).0
}

/// Reads the disk's free space. Below `LOW_DISK`, removes the ignored files of every free slot (`clean_pools`), at most
/// every `CLEAN_EVERY`; once it is back to `LOW_DISK` or more, starts again the agents the full disk stopped
/// (`restart_disk_stopped`).
fn watch_disk(app: &AppHandle) {
    let Ok(home) = home(app) else { return };
    let Some(mut free) = crate::git::free_space(&home) else { return };
    let mut disk = DISK.lock().unwrap_or_else(|e| e.into_inner());
    if free < crate::git::LOW_DISK && disk.1.is_none_or(|t| t.elapsed() > CLEAN_EVERY) {
        disk.1 = Some(Instant::now());
        let db = app.state::<Db>();
        let held = |p: &Path| with_db(&db, db::all_queue_items).map_or_else(Some, |items| holder(&items, -1, p));
        free = clean_pools(&home, &held).1.unwrap_or(free);
    }
    let was_low = std::mem::replace(&mut disk.0, free < crate::git::LOW_DISK);
    drop(disk);
    if was_low && free >= crate::git::LOW_DISK {
        restart_disk_stopped(app);
    }
}

/// What an agent the full disk stopped hears when it is started again.
const DISK_FREED: &str = "The disk was full, and space has been freed now. Check what failed for lack of space, then go on.";

/// Starts again, telling them `DISK_FREED`, the agents at work, waiting on checks or talking that the full disk stopped
/// (`restart_if_disk_stopped`).
fn restart_disk_stopped(app: &AppHandle) {
    let db = app.state::<Db>();
    let (Ok(projects), Ok(items), Ok(home)) = (with_db(&db, |c| db::list_projects(c, false)), with_db(&db, db::all_queue_items), home(app)) else { return };
    for item in items.iter().filter(|i| matches!(i.state.as_str(), "working" | "checks" | "talking")) {
        if let Err(e) = restart_if_disk_stopped(app, &projects, &home, item) {
            eprintln!("queue: item {}: could not start its agent again after the disk filled: {e}", item.id);
        }
    }
}

/// Starts item `item`'s agent again, telling it `DISK_FREED`, when the full disk stopped it: its transcript ends on "No
/// space left on device" (`disk_stopped`), or it has no terminal and ended while the disk was low. Leaves it alone when
/// it is switching, starting, restarted within `RESTART_AGAIN` (`restart_due`), or done with a report.
fn restart_if_disk_stopped(app: &AppHandle, projects: &[db::Project], home: &Path, item: &QueueItem) -> Result<(), String> {
    let (Some(pane), Some(session), Some(project)) = (item.worker_pane.as_deref(), item.worker_session_id.as_deref(), projects.iter().find(|p| p.id == item.project_id)) else { return Ok(()) };
    if left_alone(app, item) {
        return Ok(());
    }
    let dead = crate::agent::is_json(pane) && !crate::agent::alive(pane);
    let Ok(folder) = main_folder(app, project) else { return Ok(()) };
    let transcript = sessions::records_dir(&home.join(".claude"), &folder).join(format!("{session}.jsonl"));
    if !dead && !disk_stopped(&transcript) {
        return Ok(());
    }
    // Held until the agent is started, as in `restart_agents`.
    let mut restarted = RESTARTED.lock().unwrap_or_else(|e| e.into_inner());
    if !restart_due(&mut restarted, item.id, Instant::now()) {
        return Ok(());
    }
    if !dead {
        return tmux::send_auto(pane, &[], DISK_FREED);
    }
    let account = crate::agent::account(pane).unwrap_or_else(|| accounts::MAIN.into());
    resume(app, projects, item, pane, session, &account, Some(Some(DISK_FREED)))
}

/// Whether the queue leaves item `item`'s agent alone: it is switching to or from a terminal, a conversation in its
/// first seconds, or a worker that wrote its report.
fn left_alone(app: &AppHandle, item: &QueueItem) -> bool {
    let starting = STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).contains(&item.id);
    switching(item.id) || starting || item.state == "working" && report_path(app, item.id).is_ok_and(|p| p.exists())
}

/// Whether item `id` may be restarted at `now`: not restarted within `RESTART_AGAIN` (`restarted`). When it may, records
/// `now` as its restart.
fn restart_due(restarted: &mut HashMap<i64, Instant>, id: i64, now: Instant) -> bool {
    if restarted.get(&id).is_some_and(|t| now.duration_since(*t) < RESTART_AGAIN) {
        return false;
    }
    restarted.insert(id, now);
    true
}

/// Whether the transcript at `transcript` ends on a write that failed for lack of disk space: "No space left on
/// device" (ENOSPC) in its last few kilobytes.
fn disk_stopped(transcript: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(transcript) else { return false };
    let _ = file.seek(SeekFrom::End(-4096)).or_else(|_| file.seek(SeekFrom::Start(0)));
    let mut tail = Vec::new();
    let _ = file.read_to_end(&mut tail);
    let tail = String::from_utf8_lossy(&tail);
    tail.contains("No space left on device") || tail.contains("ENOSPC")
}

/// Items switching between a JSON agent and a terminal (`open_in_terminal`, `back_to_json`), and until when: the
/// queue leaves them alone meanwhile, and a second switch waits.
static SWITCHING: LazyLock<Mutex<HashMap<i64, Instant>>> = LazyLock::new(Default::default);

/// How long after a switch the queue leaves the item alone, while its new pane or process starts.
const SWITCH_SETTLE: Duration = Duration::from_secs(10);

fn switching(id: i64) -> bool {
    SWITCHING.lock().unwrap_or_else(|e| e.into_inner()).get(&id).is_some_and(|t| *t > Instant::now())
}

/// Runs `switch` for item `id` unless a switch of it is running or just ran; see `SWITCHING`.
fn guard_switch(id: i64, switch: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    {
        let mut map = SWITCHING.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if map.get(&id).is_some_and(|t| *t > now) {
            return Err("It is already switching; try again in a few seconds.".into());
        }
        // Until the switch ends: no step, restart or account move touches it.
        map.insert(id, now + Duration::from_secs(3600));
    }
    let result = switch();
    SWITCHING.lock().unwrap_or_else(|e| e.into_inner()).insert(id, Instant::now() + SWITCH_SETTLE);
    nudge();
    result
}

/// Stops item `id`'s JSON agent and resumes its session in a tmux session of the same name, so the user can work
/// in it directly, and returns its pane. Its agent folder stays, for `back_to_json`.
pub fn open_in_terminal(app: &AppHandle, id: i64) -> Result<String, String> {
    let mut opened = String::new();
    guard_switch(id, || {
        let db = app.state::<Db>();
        let item = with_db(&db, |c| db::queue_item(c, id))?;
        let (Some(pane), Some(session_id)) = (item.worker_pane.as_deref(), item.worker_session_id.as_deref()) else { return Err("Nothing runs for this item.".into()) };
        if !crate::agent::is_json(pane) {
            return Err("It already runs in a terminal.".into());
        }
        let projects = with_db(&db, |c| db::list_projects(c, false))?;
        let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This item's project no longer exists.")?;
        let account = crate::agent::account(pane).unwrap_or_else(|| accounts::MAIN.into());
        let command = resume_command(app, &item, session_id)?;
        crate::agent::stop(pane)?;
        if crate::agent::alive(pane) {
            return Err("Its agent did not stop.".into());
        }
        let name = pane.strip_prefix(crate::agent::PREFIX).unwrap_or(pane);
        let login = accounts::login(&db, &account)?;
        save_launch(&data_dir(app)?, id, &command)?;
        let terminal = tmux::start_worker(name, &main_folder(app, project)?, &login, &command)?;
        with_db(&db, |c| db::set_agent_pane(c, id, &terminal, "terminal"))?;
        opened = terminal;
        Ok(())
    })?;
    Ok(opened)
}

/// Closes item `id`'s terminal from `open_in_terminal` and resumes its session as its JSON agent again.
pub fn back_to_json(app: &AppHandle, id: i64) -> Result<(), String> {
    guard_switch(id, || {
        let db = app.state::<Db>();
        let item = with_db(&db, |c| db::queue_item(c, id))?;
        let (Some(pane), Some(session_id), Some(folder)) = (item.worker_pane.as_deref(), item.worker_session_id.as_deref(), item.agent_folder.as_deref()) else {
            return Err("This item has no agent to go back to.".into());
        };
        if crate::agent::is_json(pane) {
            return Err("It already runs without a terminal.".into());
        }
        let account = tmux::pane_session(pane).and_then(|s| tmux::account(&s)).unwrap_or_else(|| accounts::MAIN.into());
        let _ = tmux::kill_pane(pane);
        let handle = format!("{}{folder}", crate::agent::PREFIX);
        let projects = with_db(&db, |c| db::list_projects(c, false))?;
        resume(app, &projects, &item, &handle, session_id, &account, Some(None))?;
        with_db(&db, |c| db::set_agent_pane(c, id, &handle, "json")).map(drop)
    })
}

/// What an agent started again after its process ended mid-turn is told first.
const CUT_OFF: &str = "Your last turn was cut off: Harness stopped while you were working, and has started you again. Check what you had done before it stopped, then go on.";

/// The `claude` command a worker or a conversation starts with, before its first message: its session, the agents
/// file, the usage settings, the Harness tools for a conversation (`tools`), its rules, its persona (if it still exists;
/// always CONVERSATION_PERSONA for a conversation, so one saved as `researcher` or `actor` resumes as it), its model
/// and the permission mode from Settings.
fn claude_command(app: &AppHandle, session_id: &str, rules: &Path, persona: Option<&str>, model: Option<&str>, tools: bool) -> Result<String, String> {
    let db = app.state::<Db>();
    let data = data_dir(app)?;
    let q = |p: &std::path::Path| tmux::shell_quote(&p.to_string_lossy());
    // Read access to attached images through a rule, not `--add-dir`, which asks to trust the folder in every new session.
    // An absolute path in a rule starts with `//`.
    let mut settings: serde_json::Value = serde_json::from_str(&crate::usage::settings(&data.join("usage"))?).map_err(|e| e.to_string())?;
    settings["permissions"] = serde_json::json!({ "allow": [format!("Read(/{}/**)", data.join("attachments").to_string_lossy())] });
    // The user's plugins this persona may not load are off (plugins.rs); with no persona, all of them. So are the user's
    // skills named as the harness plugin's, which `--plugin-dir` loads.
    let runs_as = if tools { CONVERSATION_PERSONA } else { persona.unwrap_or_default() };
    let home_dir = home(app)?;
    let mut plugins = with_db(&db, |c| crate::plugins::settings_for(c, &home_dir, runs_as))?;
    settings["enabledPlugins"] = plugins["enabledPlugins"].take();
    settings["skillOverrides"] = plugins["skillOverrides"].take();
    // The tools' flags come before another option: `--mcp-config` and `--allowedTools` take every word up to the next one.
    let mut command = format!(
        "exec claude --session-id {session_id} --agents \"$(cat {})\" --settings {} --plugin-dir {}{} --append-system-prompt-file {}",
        q(&data.join(crate::commands::settings::AGENTS_FILE)),
        tmux::shell_quote(&settings.to_string()),
        q(&crate::plugin_dir(app)),
        if tools { crate::tools::flags(app)? } else { String::new() },
        q(rules),
    );
    let persona = if tools { Some(CONVERSATION_PERSONA) } else { persona };
    if let Some(p) = persona.filter(|p| !p.is_empty() && with_db(&db, personas::load).is_ok_and(|s| s.personas.iter().any(|x| x.name == *p))) {
        command += &format!(" --agent {}", tmux::shell_quote(p));
    }
    if let Some(m) = model {
        command += &format!(" --model {m}");
    }
    let mode = with_db(&db, crate::commands::settings::read_settings)?.permission_mode;
    if !mode.is_empty() {
        command += &format!(" --permission-mode {}", tmux::shell_quote(&mode));
    }
    Ok(command)
}

/// The rules a conversation gets after the Settings rules, the project's and the secrets rules: how to talk, and how
/// to propose a queue item (`harness queue add`, main.rs `queue_add`), and on Fable how to add a cleanup item without
/// the user (`harness queue cleanup`, main.rs `queue_cleanup`), and how to have conversation `id` woken on a schedule
/// (`harness message`, main.rs `message_cli`). With `tools`, how to operate Harness for project `project` through the
/// Harness tools (tools.rs).
fn conversation_rules(id: i64, fable: bool, tools: bool, project: &str) -> String {
    let harness = prompts::harness();
    let vars = [("harness", harness.as_str()), ("exe", &prompts::exe()), ("id", &id.to_string())];
    let mut rules = prompts::fill(prompts::text(include_str!("../../prompts/conversation.md")), &vars);
    if tools {
        rules += "\n\n";
        rules += &prompts::fill(prompts::text(include_str!("../../prompts/conversation-harness.md")), &[("project", project)]);
    }
    if fable {
        rules += "\n\n";
        rules += &prompts::fill(prompts::text(include_str!("../../prompts/conversation-cleanup.md")), &[("harness", &harness)]);
    }
    rules
}

/// The persona every conversation runs as.
const CONVERSATION_PERSONA: &str = "chat";

/// Conversations still in their first seconds, which `step` leaves alone while `watch_start` may move them to another model.
static STARTING_TALKS: LazyLock<Mutex<std::collections::HashSet<i64>>> = LazyLock::new(Mutex::default);

/// Starts a conversation in project `project` whose first message is `text` with `images`: a row in state `talking`
/// and a `claude` in its own tmux session, outside the queue and its limit, as CONVERSATION_PERSONA; `persona` may
/// name it, or `researcher` or `actor` (the two it replaced), or be empty or None. Returns the row.
pub fn start_conversation(app: &AppHandle, project: &str, text: &str, images: &[String], model: Option<&str>, persona: Option<&str>) -> Result<QueueItem, String> {
    let persona = match persona.unwrap_or("") {
        "" | CONVERSATION_PERSONA | "researcher" | "actor" => CONVERSATION_PERSONA,
        other => return Err(format!("A conversation cannot run as {other}.")),
    };
    let m = match model {
        None => 0,
        Some(name) => tmux::MODELS.iter().position(|x| *x == name).ok_or_else(|| format!("There is no model called {name}."))?,
    };
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::add_conversation(c, project, text, images, persona))?;
    with_db(&db, |c| db::add_event(c, item.id, "action", Some("add")))?;
    STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).insert(item.id);
    if let Err(e) = talk(app, item.id, m) {
        STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).remove(&item.id);
        remove_worker_files(app, item.id);
        with_db(&db, |c| db::archive_queue_item(c, item.id, false))?;
        return Err(e);
    }
    with_db(&db, |c| db::queue_item(c, item.id))
}

/// Starts conversation `id`'s `claude` on tmux::MODELS[m], records its pane, then watches its first seconds.
fn talk(app: &AppHandle, id: i64, m: usize) -> Result<(), String> {
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This project no longer exists.")?;
    let folder = main_folder(app, project)?;
    let data = data_dir(app)?;
    let account = with_db(&db, |c| accounts::pick(c, project.choice(), &crate::commands::settings::usage_dir(app)?))?;
    let login = accounts::login(&db, &account)?;
    let name = name_agent(&db, id)?;

    let global = with_db(&db, crate::commands::settings::read_settings)?.rules;
    let rules = [global.trim(), crate::commands::terminals::worker_rules(app, project)?.trim(), tmux::secrets_rules().trim(), queue_link_rules().trim(), conversation_rules(id, tmux::MODELS[m] == "fable", app.try_state::<crate::tools::Tools>().is_some(), &project.id).trim(), crate::names::rule(&name).trim()].iter().filter(|r| !r.is_empty()).copied().collect::<Vec<_>>().join("\n\n");
    let rules = tmux::write_rules(&data, &format!("worker-rules-{id}.md"), &format!("{rules}\n"))?.ok_or("The conversation has no rules.")?;
    let mut prompt = item.text.trim().to_string();
    if !item.images.is_empty() {
        prompt.push_str("\n\nImages that come with it; Read each one:\n");
        item.images.iter().for_each(|i| prompt.push_str(&format!("- {i}\n")));
    }
    let prompts = data.join("queue-prompts");
    std::fs::create_dir_all(&prompts).map_err(|e| e.to_string())?;
    let prompt_file = prompts.join(format!("{id}.md"));
    let json = json_agents(app)?;
    if !json {
        std::fs::write(&prompt_file, &prompt).map_err(|e| e.to_string())?;
    }

    let q = |p: &std::path::Path| tmux::shell_quote(&p.to_string_lossy());
    let session_id = uuid::Uuid::new_v4().to_string();
    let mut command = claude_command(app, &session_id, &rules, item.persona.as_deref(), Some(tmux::MODELS[m]), true)?;
    if m + 1 < tmux::MODELS.len() {
        command += &format!(" --fallback-model {}", tmux::MODELS[m + 1..].join(","));
    }
    if !json {
        command += &format!(" \"$(cat {f} && rm {f})\"", f = q(&prompt_file));
    }

    save_launch(&data, id, &command)?;
    let pane = start_session(app, json, &format!("queue-talk-{id}-{}", tmux::MODELS[m]), &folder, &login, &command, &prompt)?;
    let old = item.worker_pane;
    if !with_db(&db, |c| db::set_talking(c, id, &pane, &session_id, tmux::MODELS[m]))? {
        // The user ended the conversation while it started.
        let _ = tmux::kill_pane(&pane);
        remove_worker_files(app, id);
        STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        return Ok(());
    }
    with_db(&db, |c| db::set_agent_session(c, &name, &session_id))?;
    // A conversation started again on the same model without a terminal keeps its handle.
    if let Some(old) = old.filter(|o| *o != pane) {
        let _ = tmux::kill_pane(&old);
    }
    let app = app.clone();
    std::thread::spawn(move || watch_start(&app, id, &pane, m));
    Ok(())
}

/// How long a conversation's start is watched for a model it cannot use.
const TALK_START: Duration = Duration::from_secs(30);

/// Watches a conversation's first seconds: if its pane closes or shows that the model cannot be used, it starts again
/// on the next model of tmux::MODELS, as the triager does.
/// shortcut: reads the screen for the triager's phrases for 30 s only, so a reply that quotes one of them moves the
/// conversation too, and a model that runs out later stays; read the transcript's API errors if either happens.
fn watch_start(app: &AppHandle, id: i64, pane: &str, m: usize) {
    let until = Instant::now() + TALK_START;
    let failed = loop {
        std::thread::sleep(Duration::from_secs(3));
        let lines = if crate::agent::is_json(pane) { crate::agent::screen_lines(pane) } else { tmux::screen_lines(pane) };
        match lines {
            Err(_) => break true,
            Ok(lines) if model_unavailable(&lines.join("\n")) => break true,
            Ok(_) if Instant::now() >= until => break false,
            Ok(_) => {}
        }
    };
    if failed && m + 1 < tmux::MODELS.len() {
        if let Err(e) = talk(app, id, m + 1) {
            eprintln!("queue: conversation {id}: {e}");
        } else {
            return;
        }
    }
    STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
}

/// How long a pull request's head commit is open before it is judged.
const JUDGE_AFTER: Duration = Duration::from_secs(60);
/// A diff longer than this is a no without asking the judge.
const JUDGE_MAX_DIFF: usize = 200_000;

/// When this loop first saw each folder's pull request at each head commit.
static FIRST_SEEN: LazyLock<Mutex<HashMap<(String, i64, String), Instant>>> = LazyLock::new(Mutex::default);

/// One background loop, every 30 s: judges each open pull request the user wrote, in every folder of every project,
/// once its head commit has been open a minute, and saves the verdict; it merges nothing. A push moves the head, which
/// drops the verdict, so the new head is judged again. Judges run one at a time.
pub fn judge_prs(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = judge_step(&app) {
            eprintln!("judge: {e}");
        }
        std::thread::sleep(Duration::from_secs(30));
    });
}

fn judge_step(app: &AppHandle) -> Result<(), String> {
    let db = app.state::<Db>();
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let verdicts = with_db(&db, db::verdicts)?;
    // A repository in two folders is judged once.
    let mut heads = HashSet::new();
    let mut seen = HashSet::new();
    for project in &projects {
        for folder in project.project_contexts.iter().map(|f| f.path.as_str()) {
            // Not a GitHub repository, or GitHub did not answer: its verdicts stay until it does.
            let Ok(prs) = crate::git::pull_requests(Path::new(folder)) else { continue };
            let prs = prs.as_array().map_or(&[][..], |v| v);
            let open = |n: i64, head: &str| prs.iter().any(|p| p["number"] == n && p["headRefOid"] == head);
            for v in verdicts.iter().filter(|v| v.folder == folder && !open(v.number, &v.head)) {
                with_db(&db, |c| db::delete_verdict(c, folder, v.number))?;
            }
            for pr in prs {
                let (Some(number), Some(head)) = (pr["number"].as_i64(), pr["headRefOid"].as_str()) else { continue };
                let key = (folder.to_string(), number, head.to_string());
                seen.insert(key.clone());
                let first = *FIRST_SEEN.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert_with(Instant::now);
                // Only the user's own, ready pull requests: someone else's is theirs to merge. One from an item that
                // waits for the user (overnight.rs) gets no verdict, so nothing offers to merge it without them.
                if pr["mine"] != true || pr["isDraft"] == true || !heads.insert(head.to_string()) {
                    continue;
                }
                if with_db(&db, |c| db::pr_waits_for_user(c, folder, number))? {
                    continue;
                }
                let title = pr["title"].as_str().unwrap_or_default();
                match verdicts.iter().find(|v| v.folder == folder && v.number == number && v.head == head) {
                    Some(_) => {}
                    None if first.elapsed() >= JUDGE_AFTER => {
                        let (yes, reason) = judge(app, project, folder, number).unwrap_or_else(|e| (false, format!("The judge failed: {e}")));
                        with_db(&db, |c| db::save_verdict(c, folder, number, head, yes, &reason))?;
                        eprintln!("judge: #{number} {title} in {folder}: {}: {reason}", if yes { "yes" } else { "no" });
                    }
                    None => {}
                }
            }
        }
    }
    FIRST_SEEN.lock().unwrap_or_else(|e| e.into_inner()).retain(|k, _| seen.contains(k));
    Ok(())
}

/// Why the judge says no to pull request `number` (`pr`, from `gh pr view`) with diff `diff` without being asked: its
/// description has no deklonk "Before and after" table that passes (`deklonk_ready`), or its diff is too long. Otherwise
/// the message the judge is asked with.
fn judge_message(number: i64, pr: &Value, diff: &str) -> Result<String, &'static str> {
    let body = pr["body"].as_str().unwrap_or_default();
    if !deklonk_ready(body) {
        return Err("The description has no deklonk Before and after table at 100% coverage and CRAP under 10.");
    }
    if diff.len() > JUDGE_MAX_DIFF {
        return Err("The diff is too long to merge without the user.");
    }
    Ok(format!("Pull request #{number}: {}\n\n## Description\n{body}\n\n## Diff\n```diff\n{diff}\n```\n", pr["title"].as_str().unwrap_or_default()))
}

/// Asks the judge (its persona, personas::JUDGE) about pull request `number` in `folder`: whether it could merge by itself, and why.
/// A pull request `judge_message` refuses gets no without asking.
fn judge(app: &AppHandle, project: &db::Project, folder: &str, number: i64) -> Result<(bool, String), String> {
    let cwd = Path::new(folder);
    let n = number.to_string();
    let pr: Value = serde_json::from_str(&crate::git::run("gh", cwd, &["pr", "view", &n, "--json", "title,body"])?).map_err(|e| e.to_string())?;
    let diff = crate::git::run("gh", cwd, &["pr", "diff", &n])?;
    let message = match judge_message(number, &pr, &diff) {
        Ok(m) => m,
        Err(no) => return Ok((false, no.into())),
    };
    let db = app.state::<Db>();
    let account = with_db(&db, |c| accounts::pick(c, project.choice(), &crate::commands::settings::usage_dir(app)?))?;
    let login = accounts::login(&db, &account)?;
    let me = with_db(&db, |c| personas::role(c, personas::JUDGE))?;
    let home_dir = home(app)?;
    let settings = with_db(&db, |c| crate::plugins::settings_for(c, &home_dir, &me.name))?.to_string();
    let model = if me.model.is_empty() { "fable" } else { me.model.as_str() };
    let schema = json!({
        "type": "object",
        "properties": { "yes": { "type": "boolean" }, "reason": { "type": "string" } },
        "required": ["yes", "reason"],
        "additionalProperties": false,
    })
    .to_string();
    let mut cmd = Command::new("claude");
    cmd.current_dir(cwd)
        .args(["-p", "--no-session-persistence", "--model", model])
        .args(["--output-format", "json", "--json-schema", &schema])
        .args(["--tools", &me.tool_flag(), "--permission-mode", "dontAsk", "--settings", &settings])
        .args(["--strict-mcp-config", "--disable-slash-commands", "--exclude-dynamic-system-prompt-sections"])
        .args(["--append-system-prompt", &me.body])
        .arg("--plugin-dir")
        .arg(crate::plugin_dir(app))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    login.apply(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("Could not start Claude Code: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(message.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| {
        let err = String::from_utf8_lossy(&out.stderr);
        err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it gave no answer").to_string()
    })?;
    let b = &v["structured_output"];
    match (v["is_error"] == true, b["yes"].as_bool(), b["reason"].as_str()) {
        (false, Some(yes), Some(reason)) => Ok((yes, reason.trim().to_string())),
        _ => Err(v["result"].as_str().filter(|r| !r.is_empty()).unwrap_or("it returned no verdict").to_string()),
    }
}

#[cfg(test)]
mod tests;
