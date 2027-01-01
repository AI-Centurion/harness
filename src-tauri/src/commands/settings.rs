use std::collections::HashMap;
use std::path::PathBuf;

use rusqlite::Connection;
use tauri::{AppHandle, Manager, State};

use crate::db::{self, instructions_key, state_key};
use crate::{Db, with_db, home};
pub(crate) use harness_core::identifier;
use crate::commands::projects::folders_location;
use crate::{accounts, awake, notify, overnight, personas, plugins, push, queue, remote, rules, sessions, tmux, update, usage, workspace};

mod view;
mod read;
mod save;
mod rules_update;
mod checks;
mod plugin_requests;
mod project_settings;
mod pr_pins;
mod remote_access;
mod push_phones;
mod version;
mod health;
mod memory_warning;
mod usage_watch;
mod account_list;
mod project_account;
mod sidebar_state;
mod slack;
mod theme;
mod backup;
mod github_app;
pub(crate) use view::*;
pub(crate) use read::*;
pub(crate) use save::*;
pub(crate) use rules_update::*;
use checks::*;
pub(crate) use plugin_requests::*;
pub(crate) use project_settings::*;
pub(crate) use pr_pins::*;
pub(crate) use remote_access::*;
pub(crate) use push_phones::*;
pub(crate) use github_app::*;
pub(crate) use version::*;
pub(crate) use health::*;
use memory_warning::*;
pub(crate) use usage_watch::*;
pub(crate) use account_list::*;
pub(crate) use slack::*;
pub(crate) use backup::*;
pub(crate) use project_account::*;
pub(crate) use sidebar_state::*;
pub(crate) use theme::*;

/// The personas as JSON for Claude Code's `--agents`, in the app's data folder; written at app start and on each
/// Settings save, and read by each queue worker's and conversation's start.
pub(crate) const AGENTS_FILE: &str = "agents.json";

pub(crate) fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map(|d| d.with_file_name(identifier())).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
