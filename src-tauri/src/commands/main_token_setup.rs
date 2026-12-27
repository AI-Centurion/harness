//! The commands behind creating the main login's token in Settings → Remote work and on the setup page
//! (src/settings/MainTokenForm.tsx); main_token_setup.rs does the work.

use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::commands::settings::data_dir;
use crate::main_token_setup::{self, Progress};
use crate::terminal::Terminals;
use crate::{accounts, setup};

/// Runs `claude setup-token` hidden as attempt `run`, an id the page picks, and saves the token it prints;
/// `on_progress` hears how it goes, never the token.
#[tauri::command(async)]
pub(crate) fn create_main_claude_token(app: AppHandle, terms: State<Terminals>, run: String, on_progress: Channel<Progress>) -> Result<(), String> {
    let cmd = setup::claude_setup_token(&data_dir(&app)?)?;
    main_token_setup::start(&terms, &run, cmd, accounts::save_main_token, move |progress| {
        let _ = on_progress.send(progress);
    })
}

/// Types the code the sign-in page showed into attempt `run`'s `claude setup-token`.
#[tauri::command(async)]
pub(crate) fn send_main_claude_token_code(terms: State<Terminals>, run: String, code: String) -> Result<(), String> {
    main_token_setup::send_code(&terms, &run, &code)
}

/// Ends attempt `run`'s `claude setup-token`, if it still runs, without saving a token.
#[tauri::command(async)]
pub(crate) fn cancel_main_claude_token(terms: State<Terminals>, run: String) -> Result<(), String> {
    main_token_setup::cancel(&terms, &run)
}
