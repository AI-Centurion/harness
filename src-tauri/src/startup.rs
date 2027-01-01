//! What the app does once when it starts, and what it shows when that fails.

use std::error::Error;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::Connection;
use tauri::{App, AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

#[cfg(target_os = "macos")]
use crate::commands::files::ignore_unhandled_keys;
use crate::commands::prs::all_folders;
use crate::commands::settings::{data_dir, watch_usage, AGENTS_FILE};
use crate::terminal::Terminals;
use crate::*;

/// Tauri's setup hook. Tauri panics on an error from it, and macOS then only says the app quit unexpectedly; so a
/// failed start is shown in a dialog instead, and the app quits when the dialog is closed.
pub(crate) fn run(app: &mut App) -> Result<(), Box<dyn Error>> {
    eprintln!("Harness {}", app.package_info().version);
    dev_window::minimize(app);
    if let Err(e) = start(app) {
        report(app.handle(), &e.to_string());
    }
    Ok(())
}

/// Says why Harness did not start, in the log and in a dialog over no window, then quits. The dialog opens once the
/// setup hook has returned, as it needs the main thread, which the hook is on.
fn report(app: &AppHandle, reason: &str) {
    eprintln!("Harness could not start: {reason}");
    for window in app.webview_windows().values() {
        let _ = window.hide();
    }
    let mut message = format!("{reason}\n\nOpen Harness again.");
    if log_file::wanted() {
        message += &format!(" If it still does not start, the log has the details:\n{}", log_file::path().display());
    }
    // Not `app.exit`: its Exit hook (main.rs) closes what a failed start never made.
    app.dialog()
        .message(message)
        .title("Harness could not start")
        .kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::OkCustom("Quit".into()))
        .show(|_| std::process::exit(1));
}

fn start(app: &mut App) -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "macos")]
    ignore_unhandled_keys();
    let dir = data_dir(app.handle())?;
    std::fs::create_dir_all(&dir)?;
    agent::init(&dir);
    agent::watch();
    let (conn, rules_talk) = open_database(app, &dir)?;
    app.manage::<Db>(Mutex::new(conn));
    start_background_work(app);
    if let Some(talk) = rules_talk {
        let handle = app.handle().clone();
        std::thread::spawn(move || {
            if let Err(e) = queue::start_conversation(&handle, &talk.project, &talk.text, &[], None, Some("chat")) {
                eprintln!("Could not open the conversation about the new rules for agents: {e}");
            }
        });
    }
    Ok(())
}

/// The conversation to open when the rules for agents have a new default: the project it opens in and its first
/// message.
struct RulesTalk {
    project: String,
    text: String,
}

/// Opens the app's database and brings what is kept in it, and the files written from it, up to date. Also gives the
/// conversation to open about the rules for agents, if one is due.
fn open_database(app: &App, dir: &Path) -> Result<(Connection, Option<RulesTalk>), Box<dyn Error>> {
    let conn = db::open(dir.join("harness.db"))?;
    if let Err(e) = harness_core::usage::import_files(&conn, &dir.join("usage")) {
        eprintln!("usage: {e}");
    }
    db::forget_orchestrator_rules(&conn)?;
    awake::apply(awake::enabled(&conn).unwrap_or(true));
    // Best effort: a folder that cannot be made must not stop the app from starting.
    if let (Ok(home), Ok(projects)) = (home(app.handle()), db::list_projects(&conn, true)) {
        for p in projects {
            let _ = workspace::ensure(&home, &p.id);
        }
    }
    // Best effort: without it a session given a new working tree stops on Claude Code's folder trust dialog.
    if let Err(e) = home(app.handle()).and_then(|h| tmux::trust_worktrees(&h)) {
        eprintln!("Could not mark the working trees folder as trusted: {e}");
    }
    // Best effort: workers then start with the personas last written.
    if let (Ok(dir), Ok(s)) = (data_dir(app.handle()), personas::sync(&conn)) {
        let _ = std::fs::write(dir.join(AGENTS_FILE), personas::agents_json(&s.personas));
    }
    // Best effort too. The conversation about a new default opens in the project that holds Harness's own checkout
    // (a folder named harness, or harness-harness from before the repository was renamed), else the first.
    let projects = db::visible_projects(&conn, false).unwrap_or_default();
    let talk_in = projects
        .iter()
        .find(|p| p.project_contexts.iter().any(|f| Path::new(&f.path).file_name().is_some_and(|n| n == "harness" || n == "harness-harness")))
        .or(projects.first())
        .map(|p| p.id.clone());
    let rules_talk = rules::sync(&conn, dir, talk_in.is_some()).unwrap_or_else(|e| {
        eprintln!("Could not bring the rules for agents up to date: {e}");
        None
    });
    // A triager does not outlive the app (see queue.rs), nor does any other helper run.
    if let Err(e) = db::fail_all_triage(&conn) {
        eprintln!("Could not mark the triage that ended with the last run as failed: {e}");
    }
    if let Err(e) = db::end_unfinished_system_runs(&conn) {
        eprintln!("Could not end the helper runs left from the last run: {e}");
    }
    // A wait to merge lived in memory and ended with the app; GitHub's auto-merge goes on.
    if let Err(e) = db::clear_unmerged_merge_requests(&conn, queue::HARNESS_WAIT) {
        eprintln!("Could not clear the waits to merge the last run left: {e}");
    }
    if let Err(e) = update::record_version(&conn, &app.package_info().version.to_string()) {
        eprintln!("Could not record the running version: {e}");
    }
    if let Err(e) = queue::announce_commands(&conn, HARNESS_COMMANDS) {
        eprintln!("Could not tell the running agents about new harness commands: {e}");
    }
    Ok((conn, talk_in.zip(rules_talk).map(|(project, text)| RulesTalk { project, text })))
}

/// Ends the in-app assistant that Harness no longer has, when an earlier version left it running.
fn end_old_assistant() {
    if let Err(e) = agent::stop(&format!("{}{}assistant", agent::PREFIX, tmux::PREFIX)) {
        eprintln!("Could not end the old in-app assistant: {e}");
    }
}

/// Starts the watchers and the work done once at each start, and makes the state the commands use.
fn start_background_work(app: &mut App) {
    let handle = app.handle().clone();
    std::thread::spawn(move || queue::retry_failed(&handle));
    std::thread::spawn(end_old_assistant);
    // Working trees left from merges while the app was closed; on a thread, as it fetches and asks GitHub.
    // shortcut: its lines go to stderr only, as no notice exists before a window shows; after a merge they join the merge note.
    let folders = all_folders(&app.state::<Db>());
    let sweeper = app.handle().clone();
    std::thread::spawn(move || {
        git::sweep(&folders).iter().for_each(|l| eprintln!("{l}"));
        queue::tidy_disk(&sweeper);
    });
    app.manage(Terminals::default());
    app.manage(follow::FollowSessions::default());
    app.manage(sessions::ArtifactScans::default());
    app.manage(usage::TokenScans::default());
    app.manage(commands::prs::PendingMerges::default());
    app.manage(remote::Remote::default());
    app.manage(crate::server_pages::Listener::default());
    remote::watch(app.handle().clone());
    remote::own_relay::update(app.handle().clone());
    let handle = app.handle().clone();
    std::thread::spawn(move || attachments::clean(&handle));
    slack::start_polling(app.handle().clone());
    inbox::whatsapp::start(app.handle());
    comment_threads::start(app.handle().clone());
    // Without it the app still runs; conversations then start without the Harness tools.
    if let Ok(tools) = tools::start(app.handle()) {
        app.manage(tools);
        chat::watch(app.handle().clone());
    }
    app.manage(update::Updates::default());
    update::start(app.handle().clone());
    queue::watch(app.handle().clone());
    queue::judge_prs(app.handle().clone());
    queue::watch_github_runs(app.handle().clone());
    watch_usage(app.handle().clone());
    overnight::start(app.handle().clone());
    timers::start(app.handle().clone());
    timers::start_publishing(app.handle().clone());
    command_costs::start(app.handle().clone());
    backup::start(app.handle().clone());
    merged_sync::start(app.handle().clone());
    notify::watch(app.handle().clone());
    secrets::start(app.handle().clone());
}
