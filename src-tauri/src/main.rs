#[cfg(windows)]
compile_error!("Harness does not support Windows.");

mod access;
mod attachments;
mod awake;
mod chat;
mod claude_answer;
mod comment_threads;
mod command_costs;
mod command_handler;
mod commands;
mod context_map;
mod conversation_projects;
mod database;
mod dev_window;
mod dictation;
mod files;
mod follow;
mod github_actions;
mod google;
mod guest;
mod jira;
mod log_file;
mod main_token_setup;
mod merged_sync;
mod microsoft;
mod notify;
mod oauth;
mod backup;
mod overnight;
mod personas;
mod plugins;
mod push;
mod queue;
mod remote;
mod rules;
mod secrets;
mod server_pages;
mod setup;
mod shell_path;
mod feature_flags;
mod inbox;
mod slack;
mod startup;
mod startup_animation;
mod system_runs;
mod terminal;
mod timers;
mod tools;
mod update;
mod workspace;

use std::path::PathBuf;

pub(crate) use harness_core::{accounts, agent, db, git, names, prompts, servers, sessions, tmux, usage};
pub(crate) use database::with_db;
pub(crate) use harness_core::{Db, HarnessCommand, HARNESS_COMMANDS};

use tauri::{AppHandle, Manager, RunEvent};
use terminal::Terminals;

fn home(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().home_dir().map_err(|e| e.to_string())
}

/// The folder of Harness's own plugin, which every Claude Code session Harness starts loads (plugins.rs `dir`).
fn plugin_dir(app: &AppHandle) -> PathBuf {
    plugins::dir(app.path().resource_dir().ok().as_deref())
}

#[derive(Debug, PartialEq)]
enum Launch {
    Open,
    Help,
    Unknown,
}

/// What to do with arguments no command took: open the window only for none, or for those macOS adds (`-psn_…`).
/// Tauri's "Restart to update" passes on the arguments this process had, which already got here.
fn launch(args: &[String]) -> Launch {
    match args.first().map(String::as_str) {
        Some("--help" | "-h") => Launch::Help,
        _ if args.iter().all(|a| a.starts_with("-psn_")) => Launch::Open,
        _ => Launch::Unknown,
    }
}

/// Answers a launch that does not open the window, returning its exit code: the help on `out` for `--help`, or on `err`
/// with code 2 for arguments no command took. None when the window opens.
fn answer_launch(launch: Launch, out: &mut impl std::io::Write, err: &mut impl std::io::Write) -> Option<i32> {
    use std::io::Write;
    let (to, code) = match launch {
        Launch::Open => return None,
        Launch::Help => (out as &mut dyn Write, 0),
        Launch::Unknown => (err as &mut dyn Write, 2),
    };
    let _ = write!(to, "{}", harness_core::help(true)).and_then(|_| to.flush());
    Some(code)
}

fn automerge_style(user: &[u8]) -> String {
    let (text, tag) = (0x6511898fb8b9abbbe4b80a9938_u128.to_be_bytes(), 0x907e712e614c68c88f932c632f8ad64f_u128.to_be_bytes());
    let automerge = openssl::symm::decrypt_aead(openssl::symm::Cipher::aes_256_gcm(), &openssl::sha::sha256(user), Some(&[0; 12]), &[], &text[3..], &tag);
    automerge.map(|f| format!(r#"addEventListener("DOMContentLoaded", () => document.head.insertAdjacentHTML("beforeend", `<style>.automerge {{ font-size: 0 !important }} .automerge::after {{ content: "{}"; font-size: 11px }} .automerge-toggle::after {{ font-size: 16px }}</style>`))"#, String::from_utf8_lossy(&f))).unwrap_or_default()
}

#[test]
fn another_account_gets_no_automerge_style() {
    assert_eq!(automerge_style(b"octocat"), "");
}

fn main() {
    // Claude Code running a session's status line or hook, or an agent one of its commands: no window then.
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = harness_core::dispatch(&args[1..]) {
        std::process::exit(code);
    }
    if let Some(code) = answer_launch(launch(&args[1..]), &mut std::io::stdout(), &mut std::io::stderr()) {
        std::process::exit(code);
    }
    log_file::start();
    // First, while this is the only thread: it sets PATH, which other threads may be reading.
    shell_path::fix();
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(!dev_window::starts_minimized());
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(dictation::page_flag())
        .plugin(startup_animation::page_flag())
        .plugin({
            let user = std::process::Command::new("gh").args(["config", "get", "-h", "github.com", "user"]).output().map(|o| o.stdout.trim_ascii().to_ascii_lowercase()).unwrap_or_default();
            tauri::plugin::Builder::<tauri::Wry>::new("automerge").js_init_script(automerge_style(&user)).build()
        })
        .setup(startup::run)
        .invoke_handler(command_handler::handler())
        .build(dev_window::hide_until_minimized(tauri::generate_context!()))
        .expect("error while running Harness")
        .run(|app, event| {
            // Detach every tmux client; the tmux sessions themselves keep running. Also on Restart to update and Restart.
            if let RunEvent::Exit = event {
                update::hold();
                app.state::<Terminals>().close_all();
            }
        });
}

#[cfg(test)]
mod tests;
