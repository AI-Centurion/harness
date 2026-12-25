//! Extra accounts: Claude accounts, and DeepSeek accounts; and the main account's token for GitHub. Their names live in the
//! settings table; their secrets (a Claude token from `claude setup-token`, or a DeepSeek API key) live only in the
//! macOS Keychain, written and read through `/usr/bin/security` with the secret on its stdin or stdout, never on a
//! command line, where other processes could read it. No Tauri.

use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db;

mod keychain;
mod kind;
mod order;
mod login;
mod saved;
mod thresholds;
mod add_remove;
mod oauth_token;
mod github_runners;
mod selected;
use keychain::*;
pub use keychain::{backup_key, delete_jira_token, jira_token, save_backup_key, save_jira_token};
pub use keychain::{delete_github_app_key, github_app_key, save_github_app_key};
pub use kind::*;
pub use order::*;
pub use login::*;
pub use saved::*;
pub use thresholds::*;
pub use add_remove::*;
pub use oauth_token::*;
pub use github_runners::*;
pub use selected::*;

/// Settings key of the saved names, a JSON array in the order they were added.
const NAMES: &str = "claude_accounts";
/// Settings key of the saved accounts' kinds, a JSON object of name to kind; a name not in it is a Claude account.
const KINDS: &str = "claude_account_kinds";
/// Settings key of the paused names, a JSON array: saved accounts Automatic skips.
const PAUSED: &str = "claude_accounts_paused";
/// Settings key of the switch thresholds, a JSON object of Claude account name (`MAIN` included) to the percent of a
/// usage window at which Automatic moves on from it; a name not in it switches at `DEFAULT_THRESHOLD`.
const THRESHOLDS: &str = "claude_account_thresholds";
/// The percent used at which Automatic moves on from an account whose threshold was never set.
pub const DEFAULT_THRESHOLD: f64 = 95.0;
/// The main login where an account name is expected (`tmux::start_worker`, usage.rs); a name cannot hold `@`.
pub const MAIN: &str = "@main";
/// The choice that means: the first account in `order` with usage left (see `pick`).
pub const AUTO: &str = "@auto";

impl db::Project {
    /// What `pick` starts its sessions on: Automatic when it is on for the project, else its saved account.
    pub fn choice(&self) -> Option<&str> {
        if self.automatic { Some(AUTO) } else { self.account.as_deref() }
    }
}

#[cfg(test)]
mod tests;
