use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, State};

use crate::db::{self, instructions_key, Project};
use crate::terminal::Terminals;
use crate::{Db, with_db, home};
use crate::commands::settings::data_dir;
use crate::commands::prs::pane_action;
use crate::commands::settings::read_settings;
use crate::{accounts, agent, attachments, personas, plugins, queue, secrets, sessions, setup, tmux, tools};

/// The project's rules for a queue worker: the project's instructions, and the Production rules when it is set to
/// production quality. A worker gets the rules from Settings first, then these, then the secrets rules and
/// queue::WORKER_RULES.
pub(crate) fn worker_rules(app: &AppHandle, project: &Project) -> Result<String, String> {
    let instructions = with_db(&app.state::<Db>(), |c| db::get_setting(c, &instructions_key(&project.id)))?.unwrap_or_default();
    let mut rules = String::new();
    if !instructions.is_empty() {
        rules = format!("## Instructions for this project\n\n{instructions}");
    }
    if project.production {
        rules = format!("{rules}\n\n{}", tmux::PRODUCTION_RULES.trim_end());
    }
    Ok(rules.trim_start().to_string())
}

/// Held while the assistant starts, so two calls cannot both find none running and start two.
static STARTING: Mutex<()> = Mutex::new(());

/// The tool server start (`tools::Tools::start`) the assistant without a terminal was started for.
static ASSISTANT_START: Mutex<Option<String>> = Mutex::new(None);

/// Starts the assistant (see tools.rs), or finds it running, and returns its tmux session's name: Claude Code in a
/// folder of its own, on the main login, with the tool server as its only tools and no Remote Control.
#[tauri::command]
pub(crate) async fn start_assistant(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let _starting = STARTING.lock().unwrap_or_else(|e| e.into_inner());
        let tools = app.try_state::<tools::Tools>().ok_or("The assistant's tools did not start with Harness. Quit Harness and open it again.")?;
        let dir = home(&app)?.join("harness-harness").join("assistant");
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        let me = with_db(&app.state::<Db>(), |c| personas::role(c, personas::ASSISTANT))?;
        let rules = tmux::write_rules(&data_dir(&app)?, "assistant-rules.md", &me.body)?.ok_or("The assistant has no rules.")?;
        // Its persona's model, else the model from Settings.
        let model = if me.model.is_empty() { with_db(&app.state::<Db>(), read_settings)?.model } else { me.model.clone() };
        let home_dir = home(&app)?;
        let settings = with_db(&app.state::<Db>(), |c| plugins::settings_for(c, &home_dir, &me.name))?.to_string();
        let plugin = crate::plugin_dir(&app);
        let mut command = format!("claude --name {} --settings {} --plugin-dir {}", tmux::ASSISTANT, tmux::shell_quote(&settings), tmux::shell_quote(&plugin.to_string_lossy()));
        if tmux::MODELS.contains(&model.as_str()) {
            command += &format!(" --model {model}");
        }
        // Manual, so a default mode in the user's settings cannot skip the questions for the tools that ask first.
        command += &format!(
            " --append-system-prompt-file {} --mcp-config {} --strict-mcp-config --permission-mode manual --tools '' --allowedTools {}",
            tmux::shell_quote(&rules.to_string_lossy()),
            tmux::shell_quote(&tools::config_file(&app)?.to_string_lossy()),
            tmux::shell_quote(&tools::allowed()),
        );
        let handle = format!("{}{}", agent::PREFIX, tmux::ASSISTANT);
        if with_db(&app.state::<Db>(), read_settings)?.agent_mode != "json" {
            agent::stop(&handle)?;
            tmux::assistant(&dir.to_string_lossy(), &tools.start, &command)?;
            return Ok(tmux::ASSISTANT.to_string());
        }
        let mut started = ASSISTANT_START.lock().unwrap_or_else(|e| e.into_inner());
        if agent::alive(&handle) && started.as_deref() == Some(tools.start.as_str()) {
            return Ok(handle);
        }
        if tmux::sessions().iter().any(|s| s == tmux::ASSISTANT) {
            tmux::kill(tmux::ASSISTANT);
        }
        // One left from an earlier app start holds an old port and token for the tool server: it goes on with --continue.
        agent::stop(&handle)?;
        if agent::session_id(&handle).is_some() {
            command += " --continue";
        }
        with_db(&app.state::<Db>(), |c| agent::reset(c, &handle))?;
        agent::start(tmux::ASSISTANT, &dir.to_string_lossy(), &accounts::Login::main(), &command, None)?;
        *started = Some(tools.start.clone());
        Ok(handle)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(async)]
pub(crate) fn tmux_sessions() -> Vec<String> {
    tmux::sessions()
}

#[tauri::command(async)]
pub(crate) fn list_remote_sessions(app: AppHandle) -> Result<Vec<sessions::Session>, String> {
    Ok(sessions::list(&home(&app)?.join(".claude"), &crate::commands::settings::usage_dir(&app)?))
}

/// The assistant's session for its conversation page, with no pane while one of Claude Code's choices shows in
/// its terminal, so nothing is typed into it; None while Claude Code is starting.
#[tauri::command]
pub(crate) async fn assistant_state(app: AppHandle) -> Result<Option<sessions::Assistant>, String> {
    let claude = home(&app)?.join(".claude");
    tauri::async_runtime::spawn_blocking(move || {
        let handle = format!("{}{}", agent::PREFIX, tmux::ASSISTANT);
        if agent::alive(&handle) {
            // Before its first message it has no session yet; its page shows the introduction meanwhile.
            return Some(agent::session_id(&handle).map_or_else(|| sessions::Assistant::starting(&handle), |id| sessions::assistant_in(&claude, Some(handle.clone()), id)));
        }
        let mut a = sessions::assistant(&claude);
        if let Some(a) = a.as_mut() {
            a.pane = a.pane.take().filter(|p| tmux::choosing(p) == Ok(false));
        }
        a
    })
    .await
    .map_err(|e| e.to_string())
}

/// A read of an agent's log (`sessions::transcript_log`), with what the page draws after its entries until the next
/// read. Neither is read for an earlier page.
#[derive(serde::Serialize)]
pub(crate) struct TranscriptLog {
    #[serde(flatten)]
    pub page: sessions::LogPage,
    /// The shell command the agent's tmux pane shows running, which the page adds as its last call until the
    /// transcript has it.
    running: Option<String>,
    /// Messages a JSON agent's Claude Code sent that Harness has no reading for, as `sessions::raw_entries`.
    unknown: Vec<sessions::Entry>,
}

/// `pane`: the agent's tmux pane (`%<number>`), read for a call it shows running before the transcript has it.
/// `before`: a page's `start`, to read the messages before it; `after`: a page's `end`, to read what was written since.
/// With neither, the log's last messages, for opening it.
#[tauri::command(async)]
pub(crate) fn transcript_log(
    app: AppHandle,
    session_id: String,
    transcript: String,
    pane: Option<String>,
    before: Option<u64>,
    after: Option<u64>,
) -> Result<TranscriptLog, String> {
    let cursor = match (before, after) {
        (Some(before), _) => sessions::Cursor::Before(before),
        (None, Some(after)) => sessions::Cursor::After(after),
        (None, None) => sessions::Cursor::Open,
    };
    let page = sessions::transcript_log(&home(&app)?.join(".claude"), &session_id, &transcript, cursor)?;
    let pane = pane.filter(|_| before.is_none());
    let running = pane.as_deref().and_then(tmux::running_command);
    // shortcut: these go after the transcript's entries, not at their place in it; give them times if order matters.
    let unknown = pane.filter(|p| agent::is_json(p) && transcript == session_id).map_or_else(Vec::new, |p| sessions::raw_entries(&agent::unknown(&p)));
    Ok(TranscriptLog { page, running, unknown })
}

/// What queue item `item_id`'s agent was started with, for its Raw prompt tab (queue.rs `raw_prompt`).
#[tauri::command(async)]
pub(crate) fn raw_prompt(app: AppHandle, item_id: i64) -> Result<String, String> {
    queue::raw_prompt(&app, item_id)
}

// usePoll names its one argument `cwd`; here it is the session id. On a blocking thread, as a first scan reads megabytes.
#[tauri::command]
pub(crate) async fn session_artifacts(app: AppHandle, cwd: String) -> Result<Vec<sessions::Artifact>, String> {
    let claude = home(&app)?.join(".claude");
    tauri::async_runtime::spawn_blocking(move || {
        sessions::session_artifacts(&claude, &app.state::<sessions::ArtifactScans>(), &cwd)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Types `text` into a session's own tmux pane (`%<number>`) and presses Enter.
#[tauri::command]
pub(crate) async fn send_to_pane(app: AppHandle, pane: String, text: String) -> Result<(), String> {
    let claude = home(&app)?.join(".claude");
    tauri::async_runtime::spawn_blocking(move || {
        // Typing just `exit` ends the agent, as the End button does, instead of going to Claude.
        if is_exit(&text) {
            return end_pane(&app, &claude, &pane);
        }
        send_message(&app, &pane, &text)?;
        pane_action(&app, &pane, "message");
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Whether `text` is just the word `exit`, which ends the agent it is sent to.
fn is_exit(text: &str) -> bool {
    text.trim() == "exit"
}

/// The kind of account the agent in `pane` (a tmux pane or a `json:` agent) runs on, so its message box can turn
/// images off on DeepSeek; Claude when its pane is gone.
#[tauri::command]
pub(crate) async fn agent_account_kind(db: State<'_, Db>, pane: String) -> Result<accounts::Kind, String> {
    let account = tauri::async_runtime::spawn_blocking(move || queue::pane_account(&pane)).await.map_err(|e| e.to_string())?;
    account.map_or(Ok(accounts::Kind::Claude), |a| with_db(&db, |c| accounts::kind(c, &a)))
}

/// Presses Escape in a session's own tmux pane, to stop the task it is running.
#[tauri::command]
pub(crate) async fn interrupt_pane(pane: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || tmux::interrupt(&pane)).await.map_err(|e| e.to_string())?
}

/// Every message typed into a session's pane goes through here: the saved images it carries are pasted on their own,
/// so Claude Code attaches them (attachments::split, tmux::send).
fn send_message(app: &AppHandle, pane: &str, text: &str) -> Result<(), String> {
    let (images, text) = attachments::split(app, text)?;
    tmux::send(pane, &images, &text)
}

/// Moves item `id`'s agent without a terminal into a tmux terminal (queue.rs `open_in_terminal`).
#[tauri::command]
pub(crate) async fn open_in_terminal(app: AppHandle, id: i64) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || queue::open_in_terminal(&app, id)).await.map_err(|e| e.to_string())?
}

/// Moves item `id`'s agent from its terminal back to running without one (queue.rs `back_to_json`).
#[tauri::command]
pub(crate) async fn back_to_json(app: AppHandle, id: i64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || queue::back_to_json(&app, id)).await.map_err(|e| e.to_string())?
}

/// Ends the queue worker, conversation or agent in tmux pane `pane` by closing the pane: no message is sent, so it
/// spends no tokens. Any other pane is refused.
#[tauri::command]
pub(crate) async fn end_agent(app: AppHandle, pane: String) -> Result<(), String> {
    let claude = home(&app)?.join(".claude");
    tauri::async_runtime::spawn_blocking(move || end_pane(&app, &claude, &pane))
        .await
        .map_err(|e| e.to_string())?
}

/// Ends the agent in `pane` as the End button does (see `end_agent`).
fn end_pane(app: &AppHandle, claude: &Path, pane: &str) -> Result<(), String> {
    // A queue worker's item goes to Stopped, so it does not start again until the user says; a worker kept while
    // its checks run just closes, and the item waits on the checks.
    let db = app.state::<Db>();
    if let Some(item) = with_db(&db, db::all_queue_items)?.into_iter().find(|i| matches!(i.state.as_str(), "working" | "checks") && i.worker_pane.as_deref() == Some(pane)) {
        with_db(&db, |c| db::add_event(c, item.id, "action", Some("stop")))?;
        with_db(&db, |c| db::stop_work(c, item.id))?;
        // Without its pane recorded, a JSON agent is not started again (queue.rs `restart_agents`).
        with_db(&db, |c| db::close_checks_worker(c, item.id))?;
        queue::record_usage(app, &item);
        queue::remove_worker_files(app, item.id);
        queue::nudge();
        return tmux::kill_pane(pane);
    }
    // A conversation ends with its pane.
    if let Some(item) = with_db(&db, db::all_queue_items)?.into_iter().find(|i| i.state == "talking" && i.worker_pane.as_deref() == Some(pane)) {
        return end_conversation(app, &item);
    }
    if !sessions::is_agent_pane(claude, pane) {
        return Err("That pane is not an agent's.".into());
    }
    tmux::kill_pane(pane)
}

/// Ends conversation `item`: closes its pane, records its end and usage, then archives it. If its tmux pane cannot be
/// closed, the conversation stays as it is, so it can be ended again.
pub(crate) fn end_conversation(app: &AppHandle, item: &db::QueueItem) -> Result<(), String> {
    // A JSON agent is stopped once archived (`archive_conversation`): before, queue.rs `restart_agents` would start it again.
    if let Some(pane) = item.worker_pane.as_deref().filter(|p| !agent::is_json(p)) {
        close_pane(pane)?;
    }
    record_end(app, item)?;
    archive_conversation(app, item)
}

/// Closes tmux pane `pane`; one already gone is not an error.
fn close_pane(pane: &str) -> Result<(), String> {
    tmux::kill_pane(pane).or_else(|e| if is_gone(sessions::live_panes().as_ref(), pane) { Ok(()) } else { Err(e) })
}

/// Whether `pane` is known to be gone, given the `live` panes: None when tmux could not be asked.
fn is_gone(live: Option<&HashSet<String>>, pane: &str) -> bool {
    live.is_some_and(|l| !l.contains(pane))
}

/// Records conversation `item`'s end in its events, and the usage its agent spent.
fn record_end(app: &AppHandle, item: &db::QueueItem) -> Result<(), String> {
    with_db(&app.state::<Db>(), |c| db::add_event(c, item.id, "action", Some("end")))?;
    queue::record_usage(app, item);
    Ok(())
}

/// Archives conversation `item`, deletes its worker files and stops its JSON agent, then nudges the watcher.
fn archive_conversation(app: &AppHandle, item: &db::QueueItem) -> Result<(), String> {
    with_db(&app.state::<Db>(), |c| db::archive_queue_item(c, item.id, false))?;
    queue::remove_worker_files(app, item.id);
    let stopped = item.worker_pane.as_deref().filter(|p| agent::is_json(p)).map_or(Ok(()), agent::stop);
    // The watcher stops the servers the conversation started for itself.
    queue::nudge();
    stopped
}

/// Brings an agent's tmux pane (`%<number>`) to the front of its session and returns the session's name, so the
/// agent's page can show that session's terminal; see `tmux::show_pane`.
#[tauri::command]
pub(crate) async fn show_pane(pane: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || tmux::show_pane(&pane)).await.map_err(|e| e.to_string())?
}

/// Answers the AskUserQuestion showing in an agent's own tmux pane (`%<number>`); see `tmux::answer`.
#[tauri::command]
pub(crate) async fn answer_question(app: AppHandle, pane: String, answers: Vec<tmux::Answer>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if agent::is_json(&pane) {
            with_db(&app.state::<Db>(), |c| agent::answer(c, &pane, &answers))?;
        } else {
            tmux::answer(&pane, &answers)?;
        }
        pane_action(&app, &pane, "answer");
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Whether a session's own tmux pane (`%<number>`) shows a question or permission prompt; only the answer leaves the Mac.
#[tauri::command]
pub(crate) async fn pane_prompting(app: AppHandle, pane: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if agent::is_json(&pane) {
            return with_db(&app.state::<Db>(), |c| agent::pending(c, &pane)).map(|r| !r.is_empty());
        }
        tmux::prompting(&pane)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The Claude Code dialog showing in a queue worker's or conversation's tmux pane (`%<number>`), if any; see `sessions::on_screen`.
#[tauri::command]
pub(crate) async fn pane_dialog(app: AppHandle, pane: String) -> Result<Option<sessions::Asked>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if agent::is_json(&pane) {
            return with_db(&app.state::<Db>(), |c| agent::waiting(c, &pane)).ok().flatten();
        }
        sessions::on_screen(Some(&pane))
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub(crate) fn open_terminal(
    terms: State<Terminals>,
    id: String,
    session: String,
    rows: u16,
    cols: u16,
    on_output: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    terms.open(&id, &session, rows, cols, move |bytes| {
        let _ = on_output.send(InvokeResponseBody::Raw(bytes));
    })
}

#[tauri::command(async)]
pub(crate) fn write_terminal(terms: State<Terminals>, id: String, data: String) -> Result<(), String> {
    terms.write(&id, data.as_bytes())
}

#[tauri::command(async)]
pub(crate) fn resize_terminal(terms: State<Terminals>, id: String, rows: u16, cols: u16) -> Result<(), String> {
    terms.resize(&id, rows, cols)
}

#[tauri::command(async)]
pub(crate) fn close_terminal(terms: State<Terminals>, id: String) -> Result<(), String> {
    terms.close(&id)
}

/// What Harness needs on this Mac and whether each is found, for the first-start setup page. Mac window only:
/// labelled Mac in access.rs.
#[tauri::command]
pub(crate) async fn setup_check(db: State<'_, Db>) -> Result<setup::Check, String> {
    let (saved_accounts, backup) = with_db(&db, |c| Ok((!accounts::names(c)?.is_empty(), crate::backup::choice(c)?)))?;
    let mut check = tauri::async_runtime::spawn_blocking(move || setup::check(saved_accounts)).await.map_err(|e| e.to_string())?;
    check.backup = backup;
    Ok(check)
}

/// The setup page's terminal id, fixed so a second open replaces the first instead of leaving a Claude Code running.
const SETUP_TERMINAL: &str = "setup";

/// The temporary folder the setup session runs in, under the app's data folder.
fn setup_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("setup"))
}

/// Starts the temporary Claude Code session that installs what is missing, in a terminal of its own (not tmux).
/// `missing` names checklist items; only those the app knows reach the first prompt.
#[tauri::command(async)]
pub(crate) fn open_setup_terminal(
    app: AppHandle,
    terms: State<Terminals>,
    missing: Vec<String>,
    rows: u16,
    cols: u16,
    on_output: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    let dir = setup_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    terms.spawn(SETUP_TERMINAL, setup::command(&dir, &missing)?, rows, cols, move |bytes| {
        let _ = on_output.send(InvokeResponseBody::Raw(bytes));
    })
}

/// Runs `gh auth login` in the setup terminal, in place of the Claude Code session, for the user to answer.
#[tauri::command(async)]
pub(crate) fn open_gh_login(
    app: AppHandle,
    terms: State<Terminals>,
    rows: u16,
    cols: u16,
    on_output: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    let dir = setup_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    terms.spawn(SETUP_TERMINAL, setup::gh_login(&dir)?, rows, cols, move |bytes| {
        let _ = on_output.send(InvokeResponseBody::Raw(bytes));
    })
}

/// Ends the setup session and removes its folder if it is empty.
#[tauri::command(async)]
pub(crate) fn end_setup(app: AppHandle, terms: State<Terminals>) -> Result<(), String> {
    terms.close(SETUP_TERMINAL)?;
    // remove_dir refuses a folder with anything in it, which is then left for the user.
    let _ = std::fs::remove_dir(setup_dir(&app)?);
    Ok(())
}

/// The secrets agents are waiting for (see secrets.rs): name and reason, never a value.
#[tauri::command(async)]
pub(crate) fn secret_requests() -> Vec<secrets::Request> {
    secrets::requests()
}

#[tauri::command(async)]
pub(crate) fn save_secret(id: String, value: String) -> Result<(), String> {
    secrets::save(&id, &value)
}

#[tauri::command(async)]
pub(crate) fn cancel_secret(id: String) {
    secrets::cancel(&id)
}

#[cfg(test)]
mod tests;
