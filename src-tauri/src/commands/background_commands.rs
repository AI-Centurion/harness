//! The commands an agent left running in the background on this Mac, for the list above its transcript. The agent is
//! named by its session and transcript, as `transcript_log` names it, so a queue item's agent and a conversation work
//! alike.

use tauri::AppHandle;

use crate::{home, sessions};

/// The background commands transcript `transcript` of session `session_id` left running, oldest first.
#[tauri::command(async)]
pub(crate) fn background_commands(app: AppHandle, session_id: String, transcript: String) -> Result<Vec<sessions::BackgroundCommand>, String> {
    sessions::read_background_commands(&home(&app)?.join(".claude"), &session_id, &transcript)
}

/// The end of what background command `task_id` of that transcript has printed; empty when nothing yet.
#[tauri::command(async)]
pub(crate) fn background_command_output(app: AppHandle, session_id: String, transcript: String, task_id: String) -> Result<String, String> {
    sessions::read_background_output(&home(&app)?.join(".claude"), &session_id, &transcript, &task_id)
}
