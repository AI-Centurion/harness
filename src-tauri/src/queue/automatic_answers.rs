//! The Automerge and Runs on questions Harness answers itself, without asking the user, when the triager is sure of
//! both its answers: GitHub or the Mac, automerge or not.

use super::*;
use serde_json::Value;

/// The triager's answers Harness writes into an item's text: where its worker runs, and whether its pull request merges
/// by itself, or None when the item's pull requests always wait for review (`no_automerge`).
#[derive(Debug, PartialEq)]
pub(super) struct AutomaticAnswers {
    pub location: &'static str,
    pub automerge: Option<bool>,
}

/// The answers Harness writes for `item` from its triager's output `brief`: the triager is sure of both
/// (`location_automerge_sure`), names GitHub or the Mac and automerge or not, and does not recommend GitHub while
/// naming what stops the item running there. None leaves both questions to the user.
pub(super) fn answers_automatically(item: &QueueItem, brief: &Value) -> Option<AutomaticAnswers> {
    let github_is_blocked = !brief["github_blocker"].as_str().unwrap_or_default().trim().is_empty();
    let location = match brief["worker_location"].as_str()? {
        ON_GITHUB if !github_is_blocked => ON_GITHUB,
        ON_MAC => ON_MAC,
        _ => return None,
    };
    let automerge = brief["automerge"].as_bool()?;
    (brief["location_automerge_sure"].as_bool() == Some(true))
        .then_some(AutomaticAnswers { location, automerge: (!item.no_automerge).then_some(automerge) })
}

/// `text` with `Automerge: …` and `Worker location: …` lines from `answers` added where it has none: a line the user
/// wrote wins. The worker reads where it runs from the text, and a later triage finds both questions answered.
pub(super) fn with_automatic_answers(text: &str, answers: &AutomaticAnswers) -> String {
    let mut text = text.to_string();
    if let (Some(on), None) = (answers.automerge, automerge_answer(&text)) {
        let word = if on { "yes" } else { "no" };
        text = format!("{}\n\n{AUTOMERGE}: {word}", text.trim_end()).trim_start().to_string();
    }
    if location_line(&text).is_none() {
        text = with_worker_location(&text, answers.location);
    }
    text
}
