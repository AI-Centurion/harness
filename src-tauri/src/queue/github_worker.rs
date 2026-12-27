//! A worker whose `claude` runs on a GitHub Actions runner: starting it, and moving it to a new run.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::agent::{self, RemoteRun};
use crate::github_actions::{self, Dispatch};
use crate::remote::RunnerAccess;

const WORKER_ON_GITHUB: &str = prompts::text(include_str!("../../../prompts/worker-on-github.md"));

/// An item ready to start on GitHub, its branch and first message settled.
pub(super) struct GithubStart<'a> {
    pub(super) item: &'a QueueItem,
    pub(super) project: &'a db::Project,
    pub(super) agent_name: &'a str,
    pub(super) branch: &'a str,
    /// The project's main folder on this Mac.
    pub(super) folder: &'a str,
    pub(super) prompt: &'a str,
}

/// Starts the item's worker on a runner. It takes no working tree: its branch is checked out on the runner.
pub(super) fn start_github_worker(app: &AppHandle, start: &GithubStart) -> Result<(), String> {
    let GithubStart { item, project, agent_name, branch, folder, prompt } = *start;
    check_ready(app, item, Path::new(folder))?;
    github_actions::check_workflow_inputs(Path::new(folder))?;
    let db = app.state::<Db>();
    // Tickets nested under it run on their own: a worker on a runner does one.
    with_db(&db, |c| db::nested_items(c, item.id)?.iter().try_for_each(|n| db::unnest_item(c, n.id)))?;
    let data = data_dir(app)?;
    let session_id = uuid::Uuid::new_v4().to_string();
    let parts = rules_parts(app, project, "Worker instructions", &github_sections(agent_name))?;
    let rules = rules_text(&parts);
    let rules_file = tmux::write_rules(&data, &format!("worker-rules-{}.md", item.id), &rules)?.ok_or("The worker has no rules.")?;
    let model = item.model.as_deref().filter(|m| tmux::MODELS.contains(m));
    save_launch(&data, item.id, &claude_command(app, &session_id, &rules_file, item.persona.as_deref(), model, false)?)?;
    let persona = item.persona.as_deref().filter(|p| !p.is_empty() && with_db(&db, personas::load).is_ok_and(|s| s.personas.iter().any(|x| x.name == *p)));
    let agents = std::fs::read_to_string(data.join(crate::commands::settings::AGENTS_FILE)).map_err(|e| e.to_string())?;
    let setting = |key| crate::git::run("git", Path::new(folder), &["config", key]).map(|v| v.trim().to_string());
    let code_quality = is_code_quality(item.kind.as_deref());
    let mut launch = serde_json::json!({
        "session": session_id, "model": model, "persona": persona, "agents": agents, "rules": rules, "branch": branch,
        "author": { "name": setting("user.name")?, "email": setting("user.email")? },
        "environment": serde_json::Map::from_iter(tmux::AGENT_ENV.map(|(name, value)| (name.into(), value.into()))),
    });
    save_sources(app, AgentStart { id: item.id, rules: parts, persona, folder, on_github: true, first_message: prompt })?;
    if code_quality {
        launch["plugin"] = crate::plugins::harness_plugin_files(&crate::plugin_dir(app))?;
    }
    let run = RemoteRun {
        code_quality,
        repository_folder: folder.into(),
        transcript: sessions::records_dir(&home(app)?.join(".claude"), folder).join(format!("{session_id}.jsonl")),
        report: report_path(app, item.id)?,
        launch,
        ..RemoteRun::default()
    };
    let name = format!("queue-item-{}", item.id);
    let pane = start_run(app, &project.id, &name, run, Some(prompt))?;
    if !with_db(&db, |c| db::start_work(c, item.id, &pane, &session_id, branch, ""))? {
        // The item left the queue while its worker started.
        let _ = agent::stop(&pane);
        remove_worker_files(app, item.id);
        return Ok(());
    }
    with_db(&db, |c| db::set_agent_session(c, agent_name, &session_id))
}

/// Carries `item`'s session on in a new run, ending the one `pane` is on; `message` is what it is told first.
pub(super) fn resume_on_github(app: &AppHandle, item: &QueueItem, pane: &str, message: Option<&str>) -> Result<(), String> {
    let run = agent::remote_run(pane).ok_or("This agent is not on GitHub.")?;
    github_actions::check_workflow_inputs(&run.repository_folder)?;
    agent::stop(pane)?;
    let message = message.map(|message| format!("{}{message}", tmux::HORSE));
    start_run(app, &item.project_id, pane.strip_prefix(agent::PREFIX).unwrap_or(pane), run, message.as_deref()).map(drop)
}

/// The checkout on this Mac of the repository `item`'s worker changes: its pull request's, else the project's.
pub(super) fn repository_folder(app: &AppHandle, project: &db::Project, item: &QueueItem) -> Result<String, String> {
    item.pr_folder.clone().map_or_else(|| main_folder(app, project), Ok)
}

/// Whether `item`'s worker could run on GitHub (`github_is_set_up`).
pub(super) fn can_run_on_github(app: &AppHandle, project: &db::Project, item: &QueueItem) -> Result<bool, String> {
    github_is_set_up(app, &repository_folder(app, project, item)?)
}

/// Whether tasks on the repository at `folder` can run on GitHub: it has the workflow and the GitHub App is set up.
pub(super) fn github_is_set_up(app: &AppHandle, folder: &str) -> Result<bool, String> {
    Ok(github_actions::has_workflow(Path::new(folder)) && with_db(&app.state::<Db>(), github_actions::app_id)?.is_some())
}

/// What must be in place for `item` to run on GitHub, so choosing GitHub or starting there says why it cannot.
pub(super) fn check_ready(app: &AppHandle, item: &QueueItem, folder: &Path) -> Result<(), String> {
    if !github_actions::has_workflow(folder) {
        return Err("This project's repository cannot run tasks on GitHub. Use Local Mac instead.".into());
    }
    check_item_fits_github(item)?;
    with_db(&app.state::<Db>(), github_actions::app_id)?.ok_or("Set up the GitHub App in Settings first.")?;
    Ok(())
}

/// Refuses GitHub for an `item` whose own work cannot be done there, saying why.
pub(super) fn check_item_fits_github(item: &QueueItem) -> Result<(), String> {
    // The runner checks out one branch: that of the pull request a conflict or code-quality item works on.
    let kind = item.kind.as_deref();
    let on_one_pr = (kind == Some("conflict") || is_code_quality(kind)) && item.merged_prs.len() == 1;
    if !item.merged_prs.is_empty() && !on_one_pr {
        return Err("A task on several pull requests cannot run on GitHub. Use Local Mac instead.".into());
    }
    match &item.github_blocker {
        Some(reason) => Err(format!("This task cannot run on GitHub: {reason}")),
        None => Ok(()),
    }
}

/// The sections the rules of agent `agent_name` on a runner end with, which tell it nothing of secrets.
pub(super) fn github_sections(agent_name: &str) -> [String; 3] {
    [queue_link_rules(), WORKER_ON_GITHUB.to_string(), crate::names::rule(agent_name)]
}

/// A new run like `run`, whose runner is sent the images in this Mac's attachments folder `attachments` and puts its own
/// path to each in place of this one (github-runner/images.js).
pub(super) fn new_run(mut run: RemoteRun, attachments: &Path) -> RemoteRun {
    run.launch["attachments"] = attachments.to_string_lossy().into();
    RemoteRun { id: uuid::Uuid::new_v4().to_string(), asked_at: now(), ended: false, runners_replaced: 0, ..run }
}

/// One run at a time saves its secrets and is asked for: GitHub reads a repository's secrets as a run is queued.
static ASKING: Mutex<()> = Mutex::new(());

/// Puts agent `name`, of project `project_id`, on a new run like `run` and asks GitHub for it; returns the agent's handle.
fn start_run(app: &AppHandle, project_id: &str, name: &str, run: RemoteRun, first: Option<&str>) -> Result<String, String> {
    let RunnerAccess { relay_origin, room, mac_key, runner_secret } = crate::remote::runner_access(app)?;
    let db = app.state::<Db>();
    let folder = run.repository_folder.clone();
    let token = github_actions::run_token(&db, project_id, &folder)?;
    let handle = format!("{}{name}", agent::PREFIX);
    agent::stop(&handle)?;
    // Before the start, so the new run's first lines are read.
    with_db(&db, |c| agent::reset(c, &handle))?;
    let mut run = new_run(run, &crate::attachments::dir(app)?);
    // As on this Mac (accounts::login), where only a Claude login goes through the proxy; a runner signs in to Claude.
    // Its proxy's copies of the first request come back here, a run saved by an earlier version's too.
    run.launch[TRIM_PROMPTS_FIELD] = with_db(&db, harness_core::proxy::enabled)?.into();
    run.prompt_captures = data_dir(app)?.join(harness_core::proxy::PROMPT_CAPTURES);
    let (run_id, code_quality) = (run.id.clone(), run.code_quality);
    let handle = agent::start_remote(name, &accounts::Login::new(&token.account, accounts::Kind::Claude, None), run, first)?;
    crate::remote::link_for_runs(app);
    let dispatch = Dispatch { run_id: &run_id, relay_origin: &relay_origin, room: &room, mac_key: &mac_key, code_quality };
    let asked = {
        let _asking = ASKING.lock().unwrap_or_else(|e| e.into_inner());
        github_actions::save_run_token(&db, &folder, &token)
            .and_then(|()| github_actions::set_runner_secret(&folder, &runner_secret))
            .and_then(|()| github_actions::start_run(&folder, &dispatch))
    };
    if let Err(e) = asked {
        agent::end_remote_run(&handle);
        return Err(e);
    }
    Ok(handle)
}

/// How many runners a run may give up before it stays on one that has no direct link to this Mac.
const MOST_REPLACED: u32 = 2;

/// Has another runner take over from the one agent `handle` is on, which has done no work yet; false when it stays.
pub(crate) fn replace_runner(app: &AppHandle, handle: &str, run: &RemoteRun) -> bool {
    let Some(next) = next_runner(run) else { return false };
    if !agent::replace_remote_run(handle, &run.id, &next).unwrap_or(false) {
        return false;
    }
    let asked = ask_for(app, &next);
    if let Err(e) = &asked {
        eprintln!("queue: another runner could not be asked for: {e}");
        let _ = agent::replace_remote_run(handle, &next.id, run);
    }
    asked.is_ok()
}

/// The run that takes over from `run`; None when enough runners were given up.
pub(super) fn next_runner(run: &RemoteRun) -> Option<RemoteRun> {
    let runners_replaced = run.runners_replaced + 1;
    (runners_replaced <= MOST_REPLACED).then(|| RemoteRun { id: uuid::Uuid::new_v4().to_string(), asked_at: now(), runners_replaced, ..run.clone() })
}

/// Asks GitHub for `run`, with the secrets its repository was last given.
fn ask_for(app: &AppHandle, run: &RemoteRun) -> Result<(), String> {
    let RunnerAccess { relay_origin, room, mac_key, .. } = crate::remote::runner_access(app)?;
    let dispatch = Dispatch { run_id: &run.id, relay_origin: &relay_origin, room: &room, mac_key: &mac_key, code_quality: run.code_quality };
    let _asking = ASKING.lock().unwrap_or_else(|e| e.into_inner());
    github_actions::start_run(&run.repository_folder, &dispatch)
}

pub(super) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
