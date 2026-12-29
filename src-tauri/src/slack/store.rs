//! What Harness keeps about the Slack sign-in in its settings table: the workspace and the user, never a token,
//! whether new mentions are processed, the emoji that pulls a thread into Harness, the senders whose messages open no
//! tab (`ignored_senders`), and the guide to the user's voice, which signing out keeps.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::ignored_senders::{self, IgnoredSender};
use super::NEEDED_SCOPES;
use crate::db;

const WORKSPACE_KEY: &str = "slack_workspace";
const MENTIONS_KEY: &str = "slack_mentions";
const VOICE_KEY: &str = "slack_voice";
const REACTION_KEY: &str = "slack_reaction";

/// The emoji the user reacts with to pull a message's thread into Harness, until they pick another.
const DEFAULT_REACTION: &str = "reindeer-harness";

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
    /// The user scopes the token was granted; none for a sign-in from before Harness kept them.
    #[serde(default)]
    pub scopes: Vec<String>,
}

/// What the Slack tab shows. `mentions` is only true while signed in; `needs_resign_in` while the signed-in token
/// lacks one of the scopes added since the first sign-ins (`NEEDED_SCOPES`). `reaction`: the emoji's name,
/// without colons. `ignored_senders`: the signed-in workspace's senders whose messages open no tab.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Status {
    pub workspace: Option<Workspace>,
    pub mentions: bool,
    pub needs_resign_in: bool,
    pub reaction: String,
    pub ignored_senders: Vec<IgnoredSender>,
}

pub fn status(c: &Connection) -> Result<Status, String> {
    let workspace: Option<Workspace> = db::get_setting(c, WORKSPACE_KEY)?.and_then(|s| serde_json::from_str(&s).ok());
    let mentions = workspace.is_some() && db::get_setting(c, MENTIONS_KEY)?.as_deref() != Some("false");
    let needs_resign_in = workspace.as_ref().is_some_and(|w: &Workspace| NEEDED_SCOPES.iter().any(|n| !w.scopes.iter().any(|s| s == n)));
    let reaction = db::get_setting(c, REACTION_KEY)?.unwrap_or_else(|| DEFAULT_REACTION.into());
    let ignored_senders = match &workspace {
        Some(w) => ignored_senders::list(c, &w.team_id)?,
        None => Vec::new(),
    };
    Ok(Status { workspace, mentions, needs_resign_in, reaction, ignored_senders })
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

/// Takes the sender `user_id` off the signed-in workspace's ignored senders; returns those left.
pub fn stop_ignoring(c: &Connection, user_id: &str) -> Result<Vec<IgnoredSender>, String> {
    let Some(workspace) = status(c)?.workspace else { return Err("Sign in to Slack first.".into()) };
    ignored_senders::remove(c, &workspace.team_id, user_id)
}

pub fn set_mentions(c: &Connection, on: bool) -> Result<(), String> {
    if db::get_setting(c, WORKSPACE_KEY)?.is_none() {
        return Err("Sign in to Slack first.".into());
    }
    db::set_setting(c, MENTIONS_KEY, if on { "true" } else { "false" })
}

/// Keeps the emoji `typed` names, as `:name:` or `name`, and returns its name; a blank one brings back the default.
pub fn set_reaction(c: &Connection, typed: &str) -> Result<String, String> {
    let name = reaction_name(typed);
    db::set_setting(c, REACTION_KEY, &name)?;
    Ok(name)
}

/// The emoji's name in `typed`, without spaces or the colons around it.
pub fn reaction_name(typed: &str) -> String {
    let name = typed.trim().trim_matches(':').trim();
    if name.is_empty() { DEFAULT_REACTION.into() } else { name.into() }
}

/// The guide to how the user writes, and what it was learned from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Voice {
    pub guide: String,
    /// How many of the user's messages it was learned from; 0 when the user wrote it.
    pub messages: usize,
    /// When it was learned, in seconds since 1970; 0 when the user wrote it.
    pub learned_at: i64,
}

pub fn voice(c: &Connection) -> Result<Option<Voice>, String> {
    Ok(db::get_setting(c, VOICE_KEY)?.and_then(|s| serde_json::from_str(&s).ok()))
}

pub fn save_voice(c: &Connection, voice: &Voice) -> Result<(), String> {
    db::set_setting(c, VOICE_KEY, &serde_json::to_string(voice).map_err(|e| e.to_string())?)
}

/// Keeps the user's edit of the guide, with what it was learned from; an empty guide forgets it.
pub fn edit_voice(c: &Connection, guide: &str) -> Result<Option<Voice>, String> {
    let guide = guide.trim();
    if guide.is_empty() {
        c.execute("DELETE FROM settings WHERE key = ?1", [VOICE_KEY]).map_err(|e| e.to_string())?;
        return Ok(None);
    }
    let learned = voice(c)?.unwrap_or(Voice { guide: String::new(), messages: 0, learned_at: 0 });
    let edited = Voice { guide: guide.to_string(), ..learned };
    save_voice(c, &edited)?;
    Ok(Some(edited))
}
