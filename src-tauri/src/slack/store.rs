//! What Harness keeps about the Slack sign-in in its settings table: the workspace and the user, never a token, and
//! whether new mentions are processed.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db;

const WORKSPACE_KEY: &str = "slack_workspace";
const MENTIONS_KEY: &str = "slack_mentions";

/// The workspace signed in to, and as whom.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Workspace {
    pub team_id: String,
    pub team: String,
    /// Its address, `https://<name>.slack.com/`.
    pub url: String,
    pub user_id: String,
    pub user: String,
    /// When the user token runs out, in seconds since 1970; 0 when it does not.
    pub expires_at: i64,
}

/// What the Slack tab shows. `mentions` is only true while signed in.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Status {
    pub workspace: Option<Workspace>,
    pub mentions: bool,
}

pub fn status(c: &Connection) -> Result<Status, String> {
    let workspace = db::get_setting(c, WORKSPACE_KEY)?.and_then(|s| serde_json::from_str(&s).ok());
    let mentions = workspace.is_some() && db::get_setting(c, MENTIONS_KEY)?.as_deref() != Some("false");
    Ok(Status { workspace, mentions })
}

/// Keeps `workspace` after a sign-in, with mentions switched on.
pub fn save(c: &Connection, workspace: &Workspace) -> Result<Status, String> {
    db::set_setting(c, WORKSPACE_KEY, &serde_json::to_string(workspace).map_err(|e| e.to_string())?)?;
    db::set_setting(c, MENTIONS_KEY, "true")?;
    status(c)
}

/// Notes when the renewed token runs out.
pub fn renewed(c: &Connection, expires_at: i64) -> Result<(), String> {
    let Some(mut workspace) = status(c)?.workspace else { return Err("Not signed in to Slack.".into()) };
    workspace.expires_at = expires_at;
    db::set_setting(c, WORKSPACE_KEY, &serde_json::to_string(&workspace).map_err(|e| e.to_string())?)
}

pub fn clear(c: &Connection) -> Result<Status, String> {
    c.execute("DELETE FROM settings WHERE key IN (?1, ?2)", [WORKSPACE_KEY, MENTIONS_KEY]).map_err(|e| e.to_string())?;
    status(c)
}

pub fn set_mentions(c: &Connection, on: bool) -> Result<(), String> {
    if db::get_setting(c, WORKSPACE_KEY)?.is_none() {
        return Err("Sign in to Slack first.".into());
    }
    db::set_setting(c, MENTIONS_KEY, if on { "true" } else { "false" })
}
