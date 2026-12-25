//! The Automerge and Runs on questions Harness answers itself, without asking the user, when the triager names no doubt
//! about its answer: each question on its own.

use super::*;
use serde_json::Value;

/// The triager's answers Harness writes into an item's text: where its worker runs, and whether its pull request merges
/// by itself. None leaves that question to the user; `automerge` is always None when the item's pull requests always
/// wait for review (`no_automerge`).
#[derive(Debug, Default, PartialEq)]
pub(super) struct AutomaticAnswers {
    pub location: Option<&'static str>,
    pub automerge: Option<bool>,
}

/// The answers Harness writes for `item` from its triager's output `brief`. Each needs its doubt field present and blank
/// (`location_doubt`, `automerge_doubt`) and an answer: GitHub or the Mac, but not GitHub while the triager names what
/// stops the item running there; automerge or not.
pub(super) fn answers_automatically(item: &QueueItem, brief: &Value) -> AutomaticAnswers {
    let github_is_blocked = !brief["github_blocker"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .is_empty();
    let location = match brief["worker_location"].as_str() {
        Some(ON_GITHUB) if !github_is_blocked => Some(ON_GITHUB),
        Some(ON_MAC) => Some(ON_MAC),
        _ => None,
    };
    let automerge = brief["automerge"].as_bool().filter(|_| !item.no_automerge);
    AutomaticAnswers {
        location: location.filter(|_| has_no_doubt(brief, "location_doubt")),
        automerge: automerge.filter(|_| has_no_doubt(brief, "automerge_doubt")),
    }
}

/// Whether the triager left `doubt_field` blank: a missing field counts as doubt.
fn has_no_doubt(brief: &Value, doubt_field: &str) -> bool {
    brief[doubt_field]
        .as_str()
        .is_some_and(|doubt| doubt.trim().is_empty())
}

/// `text` with `Automerge: …` and `Worker location: …` lines from `answers` added where it has none: a line the user
/// wrote wins. The worker reads where it runs from the text, and a later triage finds those questions answered.
pub(super) fn with_automatic_answers(text: &str, answers: &AutomaticAnswers) -> String {
    let mut text = text.to_string();
    if let (Some(on), None) = (answers.automerge, automerge_answer(&text)) {
        let word = if on { "yes" } else { "no" };
        text = format!("{}\n\n{AUTOMERGE}: {word}", text.trim_end())
            .trim_start()
            .to_string();
    }
    if let (Some(location), None) = (answers.location, location_line(&text)) {
        text = with_worker_location(&text, location);
    }
    text
}
