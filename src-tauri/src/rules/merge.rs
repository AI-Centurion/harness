//! Bringing rules the user edited onto a new default. The default closest to their rules is taken as the one they
//! started from, so the difference between the two is their own edits; a three-way merge then reapplies those edits
//! on the new default (three_way.rs). No database, no files.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

mod rule_list;
mod side_changes;
mod three_way;

use rule_list::{is_list_rule, join_rules, split_rules};

/// Below this share of the closest default's rules still present word for word, the user's rules are taken as their
/// own, written from scratch: fewer than half left means most of what a merge would bring is not the user's starting
/// point, and its result would read as neither their rules nor the default.
const MIN_SHARE_OF_DEFAULT_RULES: f64 = 0.5;

/// A rule the user changed where the new default changed it too, so the user's version was kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptRule {
    /// The user's version; None when they had removed the rule.
    pub yours: Option<String>,
    /// The new default's version; None when the new default removed the rule.
    pub default: Option<String>,
}

/// The user's rules merged onto the new default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedRules {
    pub text: String,
    /// The new default's rules that came into the user's text: added or reworded by it.
    pub incoming_rules: Vec<String>,
    pub kept_rules: Vec<KeptRule>,
}

/// What merging the user's rules onto the new default came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    /// The rules resemble no default: the user wrote their own. They stay as they are.
    Unrelated,
    /// The current default is the closest: the user's edits are already on it. Nothing changes.
    AlreadyOnCurrentDefault,
    Merged(MergedRules),
}

/// Merges `saved` onto `current`, taking as its base the closest of `past` and `current` itself.
pub fn merge_onto_default(saved: &str, past: &[&str], current: &str) -> MergeOutcome {
    let yours = split_rules(saved);
    let Some((share, base)) = closest_default(&yours, past.iter().copied().chain([current])) else { return MergeOutcome::Unrelated };
    if share < MIN_SHARE_OF_DEFAULT_RULES {
        return MergeOutcome::Unrelated;
    }
    if base == current {
        return MergeOutcome::AlreadyOnCurrentDefault;
    }
    let merged = three_way::merge(&split_rules(base), &split_rules(current), &yours);
    let ending = if current.ends_with('\n') { "\n" } else { "" };
    MergeOutcome::Merged(MergedRules { text: format!("{}{ending}", join_rules(&merged.rules)), incoming_rules: merged.incoming_rules, kept_rules: merged.kept_rules })
}

/// The default among `defaults`, oldest first, with the largest share of its rules in `yours`, and that share. Later
/// defaults win ties, so the current default, last, wins over any past one as close as it.
fn closest_default<'a>(yours: &[String], defaults: impl Iterator<Item = &'a str>) -> Option<(f64, &'a str)> {
    let present: HashSet<&str> = yours.iter().map(String::as_str).collect();
    defaults.map(|text| (share_present(&split_rules(text), &present), text)).fold(None, |best, next| match best {
        Some(b) if b.0 > next.0 => Some(b),
        _ => Some(next),
    })
}

/// The share of `default`'s list rules found word for word in `present`; of its non-blank lines when it has no list.
fn share_present(default: &[String], present: &HashSet<&str>) -> f64 {
    let list: Vec<&String> = default.iter().filter(|r| is_list_rule(r)).collect();
    let counted = if list.is_empty() { default.iter().filter(|r| !r.trim().is_empty()).collect() } else { list };
    if counted.is_empty() {
        return 0.0;
    }
    counted.iter().filter(|r| present.contains(r.as_str())).count() as f64 / counted.len() as f64
}

#[cfg(test)]
mod tests;
