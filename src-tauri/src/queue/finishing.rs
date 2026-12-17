//! Adding the items that finish a pull request, unless another item already covers it.

use super::*;
use super::repo_copies::{copies_of, owner_in_copies, Copy};

/// Adds an item at the front of the queue of the project with folder `folder`, for pull request `number` there (a
/// `change` goes through triage there first, which holds back the items below it: see `to_start`):
/// `kind` is `checks` (fix its failed checks, `note` naming them), `conflict` (resolve its conflicts), `change` (make the
/// change `note` asks for), or a code-quality step (queue.rs `CODE_QUALITY`: run it on it, in a pull request into its
/// branch; refused while any code-quality item for the pull request is live). `merged` is refused: Harness cleans up after a merge itself. Nothing is added when the folder is no
/// project's, when an item for the same pull request and event exists in any project's copy of its GitHub repository
/// (`owner_in_copies`), or, for checks, when any item has the pull
/// request or its branch (a worker kept for it gets a checks failure from `check_pr`). Every `change` is added. A
/// conflict item that exists already and has no worker is started at once instead, whatever the project's pause.
/// A repository has one conflict item: a new conflict joins the one queued or running there (`join_conflict`). A
/// conflict also finds the rest: every other open pull request of the user's that conflicts joins the same item.
/// `manual`: a code-quality step the user pressed in the pull request's Code quality menu, which is recorded as a press
/// (`db::add_quality_press`), skips the triager and starts its worker at once, whatever the project's pause and the
/// "Agents in parallel" limit.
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
/// Every project's copy of `folder`'s repository is checked for an item that owns the pull request; with none, the item
/// is added to the project of `folder`.
#[allow(clippy::too_many_arguments)]
pub(super) fn add_one(app: &AppHandle, folder: &str, kind: &str, number: i64, title: &str, branch: &str, note: &str, start: bool, manual: bool) -> Result<&'static str, String> {
    let db = app.state::<Db>();
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let Some(project) = projects.iter().find(|p| p.project_contexts.iter().any(|f| f.path == folder)) else { return Ok("skipped") };
    // A change is never taken (`taken_by`), so its copies need no `origin` read.
    let copies = if kind == "change" { Vec::new() } else { copies_of(&projects, folder) };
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
        _ => match quality_brief(kind, number, title, branch) {
            Some((text, md)) => (text, md, "opus"),
            None => return Err(format!("No item is added for {kind}.")),
        },
    };
    let quality = is_code_quality(Some(kind));
    // Only a conflict item lists its pull requests apart from its title; the others describe themselves in their text.
    let description = if kind == "conflict" { prs_description(std::slice::from_ref(&pr)) } else { text.clone() };
    // A change is follow-up work in the user's words, and a code-quality item needs a model picked for the code it
    // cleans, so a triager briefs them, starting from Harness's brief; checks and conflict items follow fixed steps and
    // are queued as written. A step the user pressed runs Harness's brief on Opus as written.
    let triager = (kind == "change" || quality && !manual).then(|| uuid::Uuid::new_v4().to_string());
    let added = with_db(&db, |c| {
        let items = db::queue_items(c, &project.id)?;
        let copies = copies
            .iter()
            .map(|(p, f)| Ok(Copy { project: p.clone(), folder: f.clone(), items: if *p == project.id { items.clone() } else { db::queue_items(c, p)? } }))
            .collect::<Result<Vec<_>, String>>()?;
        let taken = owner_in_copies(&copies, kind, number, branch).map(|(_, i)| i);
        if let Some(i) = taken.filter(|i| start && kind == "conflict" && i.state == "queued" && i.worker_pane.is_none()) {
            return Ok(Err(i.id));
        }
        if taken.is_some() {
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
            // A code-quality item keeps the pull request it works on, which waits for it (`busy_branches`): its own
            // branch and number become its pull request's once it opens one.
            merged: (kind == "conflict" || quality).then_some(&pr),
        };
        let id = db::add_finishing_item(c, &item)?;
        if quality && manual {
            db::add_quality_press(c, folder, number, kind)?;
        }
        Ok(Ok(Some((id, md.clone()))))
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

/// The item among one project's `items` that keeps `add_finishing` from adding a `kind` item for pull request `number`
/// in `folder`, that project's copy of the repository (`owner_in_copies` asks it of every copy): one of the same
/// kind for it, or, for checks, any item with the pull request or its branch `branch`, or, for a code-quality step, any
/// code-quality item for it (`quality_item`). None for a `change`. A conflict
/// is taken only by a conflict item that can still act on it (`acts`): one that finished, or waits on its checks or in
/// review with no worker, is passed over, and a new item is added.
pub(super) fn taken_by<'a>(items: &'a [QueueItem], kind: &str, folder: &str, number: i64, branch: &str) -> Option<&'a QueueItem> {
    if kind == "change" {
        return None;
    }
    if is_code_quality(Some(kind)) {
        return quality_item(items, folder, number);
    }
    let same_pr = |i: &&QueueItem| covers(i, folder, number);
    items.iter().filter(same_pr).find(|i| i.kind.as_deref() == Some(kind) && (kind != "conflict" || acts(i)) || kind == "checks")
        .or_else(|| items.iter().find(|i| kind == "checks" && i.branch.as_deref() == Some(branch)))
}

/// The code-quality item among `items` (queue.rs `CODE_QUALITY`) for pull request `number` in `folder`: one that keeps
/// it in its `merged_prs`, before and after it opens its own pull request.
pub(crate) fn quality_item<'a>(items: &'a [QueueItem], folder: &str, number: i64) -> Option<&'a QueueItem> {
    items.iter().find(|i| is_code_quality(i.kind.as_deref()) && i.pr_folder.as_deref() == Some(folder) && i.merged_prs.iter().any(|p| p.number == number))
}

/// Whether item `i` can still act on its pull requests: it has not started yet, or a worker is running on it.
pub(super) fn acts(i: &QueueItem) -> bool {
    match i.state.as_str() {
        "queued" | "triaging" | "hold" | "clarify" => true,
        "working" | "checks" | "review" | "talking" => i.worker_pane.is_some(),
        _ => false,
    }
}
