//! The Automerge and Runs on questions Harness answers itself, without asking the user, when the triager is very sure
//! the item can be done and checked on a GitHub runner and its pull request can merge without review.

use super::*;
use serde_json::Value;

/// Whether Harness answers `item`'s Automerge and Runs on questions itself from its triager's output `brief`: the
/// triager is sure (`github_automerge_sure`), recommends GitHub and automerge, and sees nothing that stops the item
/// running on GitHub. An answer already in the item's text, or pull requests that always wait for review
/// (`no_automerge`), wins over it.
pub(super) fn answers_automatically(item: &QueueItem, brief: &Value) -> bool {
    let github_is_blocked = !brief["github_blocker"].as_str().unwrap_or_default().trim().is_empty();
    let user_says_mac = location_line(&item.text).is_some_and(|place| !place.starts_with("github"));
    brief["github_automerge_sure"].as_bool() == Some(true)
        && brief["worker_location"].as_str() == Some(ON_GITHUB)
        && brief["automerge"].as_bool() == Some(true)
        && !github_is_blocked
        && !item.no_automerge
        && automerge_answer(&item.text) != Some(false)
        && !user_says_mac
}

/// `text` with `Automerge: yes` and `Worker location: GitHub` lines added where it has no answer: the worker reads where
/// it runs from the text, and a later triage finds both questions answered.
pub(super) fn with_automatic_answers(text: &str) -> String {
    let mut text = text.to_string();
    if automerge_answer(&text).is_none() {
        text = format!("{}\n\n{AUTOMERGE}: yes", text.trim_end()).trim_start().to_string();
    }
    if location_line(&text).is_none() {
        text = with_worker_location(&text, ON_GITHUB);
    }
    text
}
