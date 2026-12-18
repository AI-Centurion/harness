//! Names for the user IDs in messages, from `users.info`, kept for as long as Harness runs; and the user groups the
//! signed-in user belongs to, from `usergroups.list`.

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::Value;

use super::api;

static NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// The name the workspace shows for `user`: their display name, else their full name, else the ID.
pub fn name(token: &str, user: &str) -> String {
    if let Some(known) = NAMES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .get(user)
    {
        return known.clone();
    }
    let Ok(v) = api::call("users.info", Some(token), &[("user", user)]) else {
        return user.to_string();
    };
    let found = shown_name(&v["user"]).unwrap_or_else(|| user.to_string());
    NAMES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(user.to_string(), found.clone());
    found
}

/// The display name, else the full name, else the account name of a `users.info` user.
pub fn shown_name(user: &Value) -> Option<String> {
    [
        &user["profile"]["display_name"],
        &user["profile"]["real_name"],
        &user["real_name"],
        &user["name"],
    ]
    .into_iter()
    .map(api::text)
    .find(|n| !n.trim().is_empty())
}

/// The IDs of the user groups `me` is in.
pub fn groups(token: &str, me: &str) -> Result<Vec<String>, String> {
    let v = api::call("usergroups.list", Some(token), &[("include_users", "true")])?;
    Ok(member_of(&v, me))
}

pub fn member_of(v: &Value, me: &str) -> Vec<String> {
    let groups = v["usergroups"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    groups
        .iter()
        .filter(|g| {
            g["users"]
                .as_array()
                .is_some_and(|users| users.iter().any(|u| u == me))
        })
        .map(|g| api::text(&g["id"]))
        .collect()
}
