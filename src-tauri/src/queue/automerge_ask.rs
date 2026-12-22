//! The Automerge question every triaged item puts to the user, and reading their answer back from the item's text.

use super::*;
use sessions::{Ask, Choice};

/// The header of the Automerge question, and the start of the line in an item's text that answers it.
pub(super) const AUTOMERGE: &str = "Automerge";
const WAIT: &str = "Wait for review";
const RECOMMENDED: &str = " (Recommended)";

/// The user's answer to the Automerge question in item text `text`: its last `Automerge: …` line, which the clarify
/// conversation writes. True for yes, on or automerge; false for no, off or wait; None when the text has no answer.
pub(super) fn automerge_answer(text: &str) -> Option<bool> {
    text.lines().rev().find_map(|line| {
        // Markdown around it, like `- **Automerge:** yes.`, does not count.
        let bare = |s: &str| {
            s.trim_matches(|c: char| c.is_whitespace() || "*_-.".contains(c))
                .to_ascii_lowercase()
        };
        let (key, value) = line.split_once(':')?;
        if bare(key) != AUTOMERGE.to_ascii_lowercase() {
            return None;
        }
        answer_word(&bare(value))
    })
}

/// What lowercase answer `value` says: true for yes, on or automerge; false for no, off or wait; None otherwise.
fn answer_word(value: &str) -> Option<bool> {
    let says = |words: &[&str]| words.iter().any(|w| value.starts_with(w));
    if says(&["yes", "on", "true", "automerge"]) {
        Some(true)
    } else if says(&["no", "off", "false", "wait"]) {
        Some(false)
    } else {
        None
    }
}

/// The Automerge question, its recommended option first: Automerge when `recommend`, else Wait for review, described by
/// the triager's `reason`.
pub(super) fn automerge_question(recommend: bool, reason: &str) -> Ask {
    let choice = |label: &str, plain: &str, recommended: bool| Choice {
        label: if recommended {
            format!("{label}{RECOMMENDED}")
        } else {
            label.to_string()
        },
        description: if recommended && !reason.is_empty() {
            reason.to_string()
        } else {
            plain.to_string()
        },
    };
    let merge = choice(
        AUTOMERGE,
        "Harness merges the pull request once its checks pass and its worker has finished.",
        recommend,
    );
    let wait = choice(
        WAIT,
        "The pull request waits for you to review and merge it.",
        !recommend,
    );
    Ask {
        question: "Should this item's pull request merge by itself once its checks pass and its worker has finished?".into(),
        header: AUTOMERGE.into(),
        options: if recommend { vec![merge, wait] } else { vec![wait, merge] },
        multi_select: false,
    }
}

/// Whether `ask` is the Automerge question.
fn is_automerge(ask: &Ask) -> bool {
    ask.header.trim().eq_ignore_ascii_case(AUTOMERGE)
}

/// `item`'s automerge and clarify questions once the user's say is in: their answer in its text sets automerge; with no
/// answer, the triager's `recommend` is only a recommendation, and `automerge_question` is asked last. Any Automerge
/// question the triager wrote itself is dropped. An item whose pull requests wait for the user whatever the answer
/// (`no_automerge`) is not asked and never merges by itself.
pub(super) fn settle_automerge(
    item: &QueueItem,
    recommend: bool,
    reason: &str,
    mut clarify: Vec<Ask>,
) -> (bool, Vec<Ask>) {
    clarify.retain(|a| !is_automerge(a));
    let answer = if item.no_automerge {
        Some(false)
    } else {
        automerge_answer(&item.text)
    };
    if let Some(on) = answer {
        return (on, clarify);
    }
    clarify.push(automerge_question(recommend, reason));
    (false, clarify)
}
