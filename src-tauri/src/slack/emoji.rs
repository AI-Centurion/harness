//! The workspace's custom emoji, from `emoji.list`, so Slack text can show `:name:` as the emoji's image. Kept in memory
//! for an hour per workspace, so showing a conversation does not call Slack each time.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{api, store, token};
use crate::{with_db, Db};

/// How long a fetched list is used before it is fetched again.
const KEEP: Duration = Duration::from_secs(60 * 60);

/// The last list fetched: when, for which workspace, and the list.
static CACHE: Mutex<Option<(Instant, String, HashMap<String, String>)>> = Mutex::new(None);

/// Each custom emoji's name with its image's address, or `alias:name` for an alias of a standard emoji. Empty when
/// signed out or when the sign-in lacks `emoji:read`.
pub fn custom(db: &Db) -> Result<HashMap<String, String>, String> {
    let Some(workspace) = with_db(db, store::status)?
        .workspace
        .filter(|w| w.scopes.iter().any(|s| s == "emoji:read"))
    else {
        return Ok(HashMap::new());
    };
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, list)) = cache
        .as_ref()
        .filter(|(at, team, _)| at.elapsed() < KEEP && *team == workspace.team_id)
    {
        return Ok(list.clone());
    }
    let list = resolve(&api::call("emoji.list", Some(&token::access(db)?), &[])?);
    *cache = Some((Instant::now(), workspace.team_id, list.clone()));
    Ok(list)
}

/// The emoji in an `emoji.list` answer, each alias of another custom emoji given that emoji's address. Any other alias
/// stays `alias:name`, for the front end to look up among the standard emoji; an alias of an alias is dropped.
pub fn resolve(v: &Value) -> HashMap<String, String> {
    let Some(emoji) = v["emoji"].as_object() else {
        return HashMap::new();
    };
    let found = emoji.iter().filter_map(|(name, value)| {
        let value = value.as_str()?;
        let Some(target) = value.strip_prefix("alias:") else {
            return Some((name.clone(), value.to_string()));
        };
        match emoji.get(target).and_then(Value::as_str) {
            Some(url) if url.starts_with("alias:") => None,
            Some(url) => Some((name.clone(), url.to_string())),
            None => Some((name.clone(), value.to_string())),
        }
    });
    found.collect()
}
