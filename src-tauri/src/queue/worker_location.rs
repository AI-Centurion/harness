//! Where an item's worker runs: the question that recommends a place, and reading the answer back from the item's text.

use super::*;
use serde_json::{json, Value};
use sessions::{Ask, Choice};

/// The start of the line in an item's text that says where its worker runs.
const WORKER_LOCATION: &str = "Worker location";
/// The header of the question that asks for it; AskUserQuestion takes at most 12 characters.
const HEADER: &str = "Runs on";
const ON_GITHUB: &str = "GitHub";
const ON_MAC: &str = "Mac";
const TRIAGE_WORKER_LOCATION: &str = prompts::text(include_str!("../../../prompts/triage-worker-location.md"));

/// Whether item text `text` sends its worker to GitHub: its last `Worker location: …` line says GitHub. Markdown
/// around it does not count.
pub(super) fn runs_on_github(text: &str) -> bool {
    location_line(text).is_some_and(|value| value.starts_with("github"))
}

fn location_line(text: &str) -> Option<String> {
    let bare = |s: &str| s.trim_matches(|c: char| c.is_whitespace() || "*_-.".contains(c)).to_ascii_lowercase();
    text.lines().rev().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (bare(key) == WORKER_LOCATION.to_ascii_lowercase()).then(|| bare(value))
    })
}

/// Asks `item`'s triager to recommend a place, when its worker could run on GitHub (`github_is_set_up`) and its text
/// does not say where: adds to its `rules` and its output `schema`. An item on several pull requests runs on the Mac.
pub(super) fn ask_triager_for_location(item: &QueueItem, github_is_set_up: bool, rules: &mut String, schema: &mut Value) {
    if !github_is_set_up || !item.merged_prs.is_empty() || location_line(&item.text).is_some() {
        return;
    }
    rules.push_str(&format!("\n{TRIAGE_WORKER_LOCATION}\n"));
    schema["properties"]["worker_location"] = json!({ "enum": [ON_GITHUB, ON_MAC] });
    schema["properties"]["worker_location_reason"] = json!({ "type": "string" });
    if let Some(required) = schema["required"].as_array_mut() {
        required.extend([json!("worker_location"), json!("worker_location_reason")]);
    }
}

/// `clarify` with the question of where the worker runs, when the triager's output `brief` recommends a place.
pub(super) fn settle_worker_location(brief: &Value, mut clarify: Vec<Ask>) -> Vec<Ask> {
    clarify.retain(|a| !a.header.trim().eq_ignore_ascii_case(HEADER));
    if let Some(recommended) = brief["worker_location"].as_str() {
        let reason = brief["worker_location_reason"].as_str().unwrap_or_default().trim();
        clarify.push(location_question(recommended == ON_GITHUB, reason));
    }
    clarify
}

/// The question, its recommended option first, described by the triager's `reason`.
pub(super) fn location_question(recommend_github: bool, reason: &str) -> Ask {
    let choice = |label: &str, plain: &str, recommended: bool| Choice {
        label: if recommended { format!("{label} (Recommended)") } else { label.to_string() },
        description: if recommended && !reason.is_empty() { reason.to_string() } else { plain.to_string() },
    };
    let github = choice(ON_GITHUB, "The worker runs on a GitHub Actions runner, with no secrets and none of the Mac's apps or files.", recommend_github);
    let mac = choice("This Mac", "The worker runs on this Mac.", !recommend_github);
    Ask {
        question: "Where should this item's worker run?".into(),
        header: HEADER.into(),
        options: if recommend_github { vec![github, mac] } else { vec![mac, github] },
        multi_select: false,
    }
}
