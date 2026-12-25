//! Names for the user IDs in messages, from `users.info` or a message's own copy of its sender's profile, kept for as
//! long as Harness runs; which of them are apps; and the user groups the signed-in user belongs to, from `usergroups.list`.

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::Value;

use super::api::{self, CallError};

/// Each user ID asked about, with its name, or None when Slack had no name for it, so it is not asked for again.
static NAMES: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

/// Each user ID looked up, with whether it is an app.
static APPS: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

fn known(user: &str) -> Option<Option<String>> {
    NAMES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(user).cloned()
}

fn keep(user: &str, name: Option<String>) {
    NAMES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(user.to_string(), name);
}

/// The name the workspace shows for `user`: their display name, else their full name, else the ID. When Slack
/// refuses, the refusal is logged once and the ID kept; when Slack cannot be reached, the next read asks again.
pub fn name(token: &str, user: &str) -> String {
    name_from(user, |user| api::call("users.info", Some(token), &[("user", user)]))
}

/// `name`, with `users_info` answering Slack's `users.info` for a user.
pub fn name_from(user: &str, users_info: impl FnOnce(&str) -> Result<Value, CallError>) -> String {
    if let Some(found) = known(user) {
        return found.unwrap_or_else(|| user.to_string());
    }
    let found = match users_info(user) {
        Ok(v) => shown_name(&v["user"]),
        Err(e @ CallError::Refused { .. }) => {
            eprintln!("Slack: no name for {user}: {e}");
            None
        }
        Err(_) => return user.to_string(),
    };
    keep(user, found.clone());
    found.unwrap_or_else(|| user.to_string())
}

/// Whether `user` is an app; None until `look_up_app` has found out.
pub fn known_app(user: &str) -> Option<bool> {
    APPS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(user).copied()
}

/// Asks Slack whether `user` is an app, for `known_app`.
pub fn look_up_app(token: &str, user: &str) {
    look_up_app_from(user, |user| api::call("users.info", Some(token), &[("user", user)]));
}

/// `look_up_app`, with `users_info` answering Slack's `users.info` for a user. A user Slack will not tell about counts
/// as no app; when Slack is busy or cannot be reached, the user stays unknown, to be looked up again.
pub fn look_up_app_from(user: &str, users_info: impl FnOnce(&str) -> Result<Value, CallError>) {
    let is_app = match users_info(user) {
        Ok(v) => v["user"]["is_bot"] == true,
        Err(e @ CallError::Refused { .. }) if !e.is_rate_limit() => false,
        Err(_) => return,
    };
    APPS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(user.to_string(), is_app);
}

/// Keeps the name in `m`'s copy of its sender's profile, which Slack sends with messages from people in other
/// organizations too, whom `users.info` may not know.
pub fn learn(m: &Value) {
    let user = api::text(&m["user"]);
    let Some(name) = profile_name(&m["user_profile"]) else { return };
    if !user.is_empty() && known(&user).flatten().is_none() {
        keep(&user, Some(name));
    }
}

/// The display name, else the full name, else the account name of a `users.info` user.
pub fn shown_name(user: &Value) -> Option<String> {
    profile_name(&user["profile"]).or_else(|| first([&user["real_name"], &user["name"]]))
}

/// The display name, else the full name, of a profile, in the forms Slack sends them.
pub fn profile_name(profile: &Value) -> Option<String> {
    first([&profile["display_name"], &profile["display_name_normalized"], &profile["real_name"], &profile["real_name_normalized"]])
}

fn first<const N: usize>(fields: [&Value; N]) -> Option<String> {
    fields.into_iter().map(api::text).find(|n| !n.trim().is_empty())
}

/// The IDs of the user groups `me` is in.
pub fn groups(token: &str, me: &str) -> Result<Vec<String>, String> {
    let v = api::call("usergroups.list", Some(token), &[("include_users", "true")])?;
    Ok(member_of(&v, me))
}

pub fn member_of(v: &Value, me: &str) -> Vec<String> {
    let groups = v["usergroups"].as_array().map(Vec::as_slice).unwrap_or_default();
    groups
        .iter()
        .filter(|g| g["users"].as_array().is_some_and(|users| users.iter().any(|u| u == me)))
        .map(|g| api::text(&g["id"]))
        .collect()
}
