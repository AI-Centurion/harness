//! Starting a worker on an item: its account, branch and working tree.

use super::*;

/// Why an item waits while another item's worker is on its branch.
const BRANCH_IN_USE: &str = "Another task's worker is still on this task's branch.";

/// Starts a worker for a queued item: `claude` with the item's persona and model, in the project's main folder, on
/// the project's account. Its fixed instructions go in a file passed as the system prompt;
/// what varies (the working tree, the item and its brief) is its first message.
/// Starts item `id`'s worker, or leaves it queued, waiting for a working tree (`take_slot`); `now`: "do it now".
/// `only_on_github`: this Mac's limits were not checked for it, so it stays queued if it was moved to the Mac meanwhile.
pub(super) fn start_worker(app: &AppHandle, projects: &[db::Project], id: i64, now: bool, only_on_github: bool) -> Result<(), String> {
    let _starting = STARTING.lock().unwrap_or_else(|e| e.into_inner());
    let db = app.state::<Db>();
    let mut item = with_db(&db, |c| db::queue_item(c, id))?;
    // Another start got here first.
    if item.state != "queued" || (only_on_github && !runs_on_github(&item.text)) {
        return Ok(());
    }
    // "Do it now" too waits for the other worker, and is tried again at each `step`.
    if with_db(&db, db::all_queue_items)?.iter().any(|b| works_on_branch_of(b, &item)) {
        return with_db(&db, |c| db::set_waiting(c, id, Some(BRANCH_IN_USE)));
    }
    if item.kind.as_deref() == Some("merged") {
        return Err("Harness cleans up after a merged pull request itself; this item has nothing to run.".into());
    }
    // A nested ticket started on its own leaves its bundle: its own worker does it.
    if item.lead_id.take().is_some() {
        with_db(&db, |c| db::unnest_item(c, id))?;
    }
    let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This item's project no longer exists.")?;
    let name = name_agent(&db, id)?;
    item.agent_name = Some(name.clone());
    let folder = main_folder(app, project)?;
    let data = data_dir(app)?;
    let account = with_db(&db, |c| accounts::pick(c, project.choice()))?;
    let login = accounts::login(&db, &account)?;

    // A started item keeps its branch, so a worker that starts again continues the last one's work in whichever slot is
    // free.
    let branch = match item.branch.clone() {
        Some(b) => b,
        None => free_branch(Path::new(item.pr_folder.as_deref().unwrap_or(&folder)), &branch_base(&item)),
    };
    if runs_on_github(&item.text) {
        let report = report_path(app, id)?;
        std::fs::create_dir_all(report.parent().unwrap_or(&data)).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&report);
        let prompt = worker_prompt(&item, &branch, false, &brief(app, id));
        let start = GithubStart { item: &item, project, agent_name: &name, branch: &branch, folder: item.pr_folder.as_deref().unwrap_or(&folder), prompt: &prompt };
        return start_github_worker(app, &start);
    }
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
            crate::git::Take::Wait(_) | crate::git::Take::DiskFull(_) => return Ok(()),
        },
    };
    let bundle = bundle_branches(&db, &item, Path::new(repo), &branch)?;
    let report = report_path(app, id)?;
    std::fs::create_dir_all(report.parent().unwrap_or(&data)).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&report);

    // The rules from Settings, then the project's, then the secrets rules and the worker's own.
    let global = with_db(&db, crate::commands::settings::read_settings)?.rules;
    let rules = worker_rules_text(global, crate::commands::terminals::worker_rules(app, project)?, &name, item.model.as_deref());
    let rules = tmux::write_rules(&data, &format!("worker-rules-{id}.md"), &rules)?.ok_or("The worker has no rules.")?;
    let prompt = worker_prompt(&item, &branch, resumed, &brief(app, id)) + &bundle_prompt(&branch, &bundle, &|n| brief(app, n));

    let session_id = uuid::Uuid::new_v4().to_string();
    let model = item.model.as_deref().filter(|m| tmux::MODELS.contains(m));
    let command = claude_command(app, &session_id, &rules, item.persona.as_deref(), model, false)? + &command_tail(&worktree, &prs);

    save_launch(&data, id, &command)?;
    let rules = rules_parts(app, project, "Worker instructions", &worker_sections(&name, item.model.as_deref()))?;
    save_sources(app, AgentStart { id, rules, persona: item.persona.as_deref(), folder: &folder, on_github: false, first_message: &prompt })?;
    let pane = start_session(app, &format!("queue-item-{id}"), &folder, &login, &command, &prompt)?;
    if !with_db(&db, |c| db::start_work(c, id, &pane, &session_id, &branch, &worktree))? {
        // The item left the queue (deleted, put on hold) while its worker started.
        let _ = tmux::kill_pane(&pane);
        remove_worker_files(app, id);
        return Ok(());
    }
    with_db(&db, |c| {
        start_bundle(c, &bundle)?;
        db::set_agent_session(c, &name, &session_id)
    })
}

/// The name of task `id`'s agent: the one it has, else an unused adjective-animal pair from a random place in the lists.
pub(super) fn name_agent(db: &Db, id: i64) -> Result<String, String> {
    with_db(db, |c| db::name_agent(c, id, uuid::Uuid::new_v4().as_u128() as usize))
}

/// The branch name a new worker for `item` starts from, before `free_branch` makes it unique: a slug of the item's name,
/// else its description, else its text, cut to 48 characters, with no trailing hyphen.
pub(super) fn branch_base(item: &QueueItem) -> String {
    let name = [item.name.as_deref(), item.description.as_deref()].into_iter().flatten().find(|n| !n.trim().is_empty());
    let mut branch = tmux::slug(name.unwrap_or(&item.text));
    branch.truncate(branch.char_indices().nth(48).map_or(branch.len(), |(i, _)| i));
    branch.trim_end_matches('-').to_string()
}

/// The working tree a worker keeps instead of taking a slot: `legacy`, a branch-named tree from before slots, else the
/// tree its first pull request was built in when every one of `prs` has one. None when it needs a slot.
pub(super) fn kept_worktree(legacy: Option<String>, prs: &[db::MergedPr]) -> Option<String> {
    legacy.or_else(|| prs.first().and_then(|pr| pr.worktree.clone()).filter(|_| prs.iter().all(|pr| pr.worktree.is_some())))
}
