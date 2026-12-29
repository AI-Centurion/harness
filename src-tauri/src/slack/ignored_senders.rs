//! The Slack senders, apps or people, whose messages open no tab, such as Google Calendar. Kept in one settings key
//! with the workspace they belong to, since user IDs belong to one: another workspace's list reads as empty.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::api;
use super::search::Hit;
use crate::db;

const KEY: &str = "slack_ignored_senders";

/// A sender whose messages open no tab: their Slack user ID and the name shown for them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct IgnoredSender {
    pub user_id: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    team_id: String,
    senders: Vec<IgnoredSender>,
}

/// The senders ignored in the workspace `team_id`.
pub fn list(c: &Connection, team_id: &str) -> Result<Vec<IgnoredSender>, String> {
    Ok(saved(c)?.filter(|s| s.team_id == team_id).map(|s| s.senders).unwrap_or_default())
}

/// Adds `sender` to the workspace `team_id`'s list, once; returns the list.
pub fn add(c: &Connection, team_id: &str, sender: IgnoredSender) -> Result<Vec<IgnoredSender>, String> {
    let mut senders = list(c, team_id)?;
    if !senders.iter().any(|s| s.user_id == sender.user_id) {
        senders.push(sender);
    }
    save(c, team_id, senders)
}

/// Takes the sender `user_id` off the workspace `team_id`'s list; returns the list.
pub fn remove(c: &Connection, team_id: &str, user_id: &str) -> Result<Vec<IgnoredSender>, String> {
    let mut senders = list(c, team_id)?;
    senders.retain(|s| s.user_id != user_id);
    save(c, team_id, senders)
}

/// Whether one of `senders` sent `hit`, or is the app or person its direct message is with: an app's message can
/// carry only a `bot_id`.
pub fn sent_by_any(hit: &Hit, senders: &[IgnoredSender]) -> bool {
    let mut ids = vec![api::text(&hit.raw["user"])];
    if hit.direct {
        ids.push(api::text(&hit.raw["channel"]["user"]));
    }
    ids.iter().filter(|id| !id.is_empty()).any(|id| senders.iter().any(|s| &s.user_id == id))
}

fn saved(c: &Connection) -> Result<Option<Saved>, String> {
    Ok(db::get_setting(c, KEY)?.and_then(|s| serde_json::from_str(&s).ok()))
}

fn save(c: &Connection, team_id: &str, senders: Vec<IgnoredSender>) -> Result<Vec<IgnoredSender>, String> {
    let saved = Saved { team_id: team_id.into(), senders };
    db::set_setting(c, KEY, &serde_json::to_string(&saved).map_err(|e| e.to_string())?)?;
    Ok(saved.senders)
}
