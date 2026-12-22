//! Marking an issue done. Each Jira project has its own statuses, so the status is one of its Done category that Jira
//! offers for the issue as it stands.

use serde_json::{json, Value};

use super::request::{get, post};
use super::Login;

/// Moves issue `key` to a status in the Done category; nothing to do when it is in one already.
pub fn mark_done(login: &Login, key: &str) -> Result<(), String> {
    let path = format!("/rest/api/3/issue/{key}");
    let issue = get(login, &path, &[("fields", "status")])?;
    let status = &issue["fields"]["status"];
    if is_done(status) {
        return Ok(());
    }
    let offered = get(login, &format!("{path}/transitions"), &[])?;
    let id = done_transition(&offered).ok_or_else(|| {
        format!(
            "Jira offers no change from the status “{}” to a done status.",
            status["name"].as_str().unwrap_or_default()
        )
    })?;
    post(
        login,
        &format!("{path}/transitions"),
        &json!({ "transition": { "id": id } }),
    )?;
    Ok(())
}

pub(super) fn is_done(status: &Value) -> bool {
    status["statusCategory"]["key"] == "done"
}

/// The id of the offered transition to a done status: to the one named Done when there is one, as others may be
/// “Won't do” or “Duplicate”.
fn done_transition(offered: &Value) -> Option<&str> {
    let to_done = || {
        offered["transitions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| is_done(&t["to"]))
    };
    let named_done = to_done().find(|t| {
        t["to"]["name"]
            .as_str()
            .is_some_and(|n| n.eq_ignore_ascii_case("done"))
    });
    named_done.or_else(|| to_done().next())?["id"].as_str()
}
