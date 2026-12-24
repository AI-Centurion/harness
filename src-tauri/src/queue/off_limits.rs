//! Moving workers off an account at its usage limit, and resuming them.

use super::*;

/// The first message an agent restarted mid-work by `move_off_limits` gets.
pub(super) const CONTINUE: &str = prompts::text(include_str!("../../../prompts/messages/continue.md"));

/// Moves each running worker and conversation of a project on Automatic off an account at its switch threshold, to the
/// one `accounts::pick` gives: restarts its Claude in the same pane, resuming the same session. Run every minute (main.rs
/// `watch_usage`). A session stays when every account is at its threshold, so it moves once per threshold reached.
/// One cut off mid-work is told `CONTINUE` (`goes_on_after_move`).
pub fn move_off_limits(app: &AppHandle) -> Result<(), String> {
    let db = app.state::<Db>();
    let usage = crate::commands::settings::usage_dir(app)?;
    let now = crate::usage::now();
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    for item in with_db(&db, db::all_queue_items)? {
        let (Some(pane), Some(session_id)) = (item.worker_pane.as_deref(), item.worker_session_id.as_deref()) else { continue };
        let on_auto = projects.iter().any(|p| p.id == item.project_id && p.automatic);
        // A conversation's first seconds belong to `watch_start`.
        let starting = STARTING_TALKS.lock().unwrap_or_else(|e| e.into_inner()).contains(&item.id) || switching(item.id);
        if !on_auto || starting || !matches!(item.state.as_str(), "working" | "checks" | "talking") {
            continue;
        }
        // A run on GitHub keeps the token it started with; its next one picks again (`github_worker::start_run`).
        if crate::agent::remote_run(pane).is_some() {
            continue;
        }
        let Some(current) = pane_account(pane) else { continue };
        let Some(next) = with_db(&db, |c| move_to(c, &current, now))? else { continue };
        if let Err(e) = move_agent(app, &projects, &item, pane, session_id, &next, &usage) {
            eprintln!("queue: item {}: could not move it to {next}: {e}", item.id);
        }
    }
    Ok(())
}

/// Restarts `item`'s agent on account `next`, unless it `waits_on_open_question`; `usage` is the usage folder.
fn move_agent(app: &AppHandle, projects: &[db::Project], item: &QueueItem, pane: &str, session_id: &str, next: &str, usage: &Path) -> Result<(), String> {
    let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This item's project no longer exists.")?;
    let records = sessions::session_dir(&home(app)?.join(".claude"), &main_folder(app, project)?, session_id);
    let turn = read_turn_state(app, item, pane, &records, session_id)?;
    let failed = crate::usage::stop_failure(usage, &records, session_id).is_some();
    if waits_on_open_question(&turn, failed) {
        return Ok(());
    }
    resume(app, projects, item, pane, session_id, next, goes_on_after_move(&turn, failed).then_some(CONTINUE))?;
    // Moved: its stop at the limit is dealt with.
    crate::usage::clear_stop(usage, session_id);
    Ok(())
}

/// Whether an agent in state `turn` waits mid-turn for the user's answer. The question would be lost with its process,
/// so `move_off_limits` moves it only once it is answered. One whose turn `failed`, as at a usage limit, asks nothing.
pub(super) fn waits_on_open_question(turn: &TurnState, failed: bool) -> bool {
    turn.asking && !turn.ended && !failed
}

/// Whether an agent moved to another account in state `turn` is told to go on: the move cuts its work off, or its last
/// turn `failed`, as at a usage limit, and it has not reported.
pub(super) fn goes_on_after_move(turn: &TurnState, failed: bool) -> bool {
    is_cut_off(turn) || failed && !turn.reported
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
pub(super) fn can_move(app: &AppHandle, on_auto: bool, pane: &str) -> bool {
    let Some(current) = pane_account(pane).filter(|_| on_auto) else { return false };
    with_db(&app.state::<Db>(), |c| move_to(c, &current, crate::usage::now())).is_ok_and(|next| next.is_some())
}

/// The account Automatic would move an agent of a project on Automatic off `current` to at `now`: the one it picks,
/// when `current` is at its switch threshold and that one is not.
fn move_to(c: &rusqlite::Connection, current: &str, now: u64) -> Result<Option<String>, String> {
    let next = accounts::pick(c, Some(accounts::AUTO))?;
    let moves = moves_off_limit(true, accounts::at_threshold(c, current, now)?, accounts::at_threshold(c, &next, now)?);
    Ok(moves.then_some(next))
}

/// Starts `item`'s session `session_id` again with `--resume` on `account`, in its tmux pane `pane` or as its `json:`
/// agent. `note` is the first message it gets, for one cut off mid-work; with None it waits for a message.
pub(super) fn resume(app: &AppHandle, projects: &[db::Project], item: &QueueItem, pane: &str, session_id: &str, account: &str, note: Option<&str>) -> Result<(), String> {
    if crate::agent::remote_run(pane).is_some() {
        return resume_on_github(app, item, pane, note);
    }
    let login = accounts::login(&app.state::<Db>(), account)?;
    let mut command = resume_command(app, item, session_id)?;
    let json = crate::agent::is_json(pane);
    if let Some(note) = note.filter(|_| !json) {
        command = add_first_message(&command, note);
    }
    save_launch(&data_dir(app)?, item.id, &command)?;
    if !json {
        let session = tmux::pane_session(pane).ok_or("Its tmux pane is gone.")?;
        return tmux::restart(&session, pane, &login, &command);
    }
    let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This item's project no longer exists.")?;
    let first = note.map(|message| format!("{}{message}", tmux::HORSE));
    crate::agent::stop(pane)?;
    with_db(&app.state::<Db>(), |c| crate::agent::reset(c, pane))?;
    let name = pane.strip_prefix(crate::agent::PREFIX).unwrap_or(pane);
    crate::agent::start(name, &main_folder(app, project)?, &login, &command, first.as_deref()).map(drop)
}

/// The `claude --resume` command that goes on with `item`'s session `session_id`, before any first message.
pub(super) fn resume_command(app: &AppHandle, item: &QueueItem, session_id: &str) -> Result<String, String> {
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
