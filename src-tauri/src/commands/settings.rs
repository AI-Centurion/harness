use std::collections::HashMap;
use std::path::PathBuf;

use rusqlite::Connection;
use tauri::{AppHandle, Manager, State};

use crate::commands::projects::folders_location;
use crate::db::{self, instructions_key, state_key};
use crate::{
    accounts, awake, notify, overnight, personas, plugins, push, queue, remote, sessions, tmux,
    update, usage, workspace,
};
use crate::{home, with_db, Db};
pub(crate) use harness_core::identifier;

mod account_list;
mod backup;
mod checks;
mod health;
mod plugin_requests;
mod pr_pins;
mod project_account;
mod project_settings;
mod push_phones;
mod read;
mod remote_access;
mod save;
mod sidebar_state;
mod slack;
mod theme;
mod usage_watch;
mod version;
mod view;
pub(crate) use account_list::*;
pub(crate) use backup::*;
use checks::*;
pub(crate) use health::*;
pub(crate) use plugin_requests::*;
pub(crate) use pr_pins::*;
pub(crate) use project_account::*;
pub(crate) use project_settings::*;
pub(crate) use push_phones::*;
pub(crate) use read::*;
pub(crate) use remote_access::*;
pub(crate) use save::*;
pub(crate) use sidebar_state::*;
pub(crate) use slack::*;
pub(crate) use theme::*;
pub(crate) use usage_watch::*;
pub(crate) use version::*;
pub(crate) use view::*;

/// The personas as JSON for Claude Code's `--agents`, in the app's data folder; written at app start and on each
/// Settings save, and read by each queue worker's and conversation's start.
pub(crate) const AGENTS_FILE: &str = "agents.json";

pub(crate) fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|d| d.with_file_name(identifier()))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
