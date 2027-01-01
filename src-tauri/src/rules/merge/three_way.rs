//! The three-way merge, rule by rule: the new default's changes to the base and the user's are both applied. Only a
//! rule both sides changed is settled, in the user's favour; rules both sides added at the same place are all kept.

use super::side_changes::{side_changes, RuleFate};
use super::KeptRule;

/// The merged rules, the new default's rules that came in, and the user's rules kept over the default's.
pub(super) struct ThreeWayMerge {
    pub(super) rules: Vec<String>,
    pub(super) incoming_rules: Vec<String>,
    pub(super) kept_rules: Vec<KeptRule>,
}

/// Applies the changes from `base` to `default`, and those from `base` to `yours`, to `base`.
pub(super) fn merge(base: &[String], default: &[String], yours: &[String]) -> ThreeWayMerge {
    let (from_default, from_yours) = (side_changes(base, default), side_changes(base, yours));
    let mut merged = ThreeWayMerge { rules: Vec::new(), incoming_rules: Vec::new(), kept_rules: Vec::new() };
    for (i, added_by_default) in from_default.added.iter().enumerate() {
        // The user's additions first, so a line they added at the end of a section stays there.
        let added_by_you = &from_yours.added[i];
        merged.rules.extend(added_by_you.iter().cloned());
        for rule in added_by_default.iter().filter(|r| !added_by_you.contains(r)) {
            merged.take_incoming(rule);
        }
        if let Some(rule) = base.get(i) {
            merged.settle(rule, &from_default.fates[i], &from_yours.fates[i]);
        }
    }
    merged
}

impl ThreeWayMerge {
    /// Adds the new default's `rule`, listing it as incoming unless it is blank.
    fn take_incoming(&mut self, rule: &str) {
        if !rule.trim().is_empty() {
            self.incoming_rules.push(rule.to_string());
        }
        self.rules.push(rule.to_string());
    }

    /// Adds what is left of the base's `rule` after what the default and the user did to it.
    fn settle(&mut self, rule: &str, by_default: &RuleFate, by_you: &RuleFate) {
        use RuleFate::*;
        match (by_default, by_you) {
            (Kept, Kept) => self.rules.push(rule.to_string()),
            (Kept, Reworded(yours)) => self.rules.push(yours.clone()),
            (Reworded(default), Kept) => self.take_incoming(default),
            (Reworded(default), Reworded(yours)) if default == yours => self.rules.push(yours.clone()),
            (Kept | Removed, Removed) | (Removed, Kept) => {}
            (Reworded(default), Reworded(yours)) => self.keep_yours(Some(yours), Some(default)),
            (Reworded(default), Removed) => self.keep_yours(None, Some(default)),
            (Removed, Reworded(yours)) => self.keep_yours(Some(yours), None),
        }
    }

    /// Keeps the user's version of a rule both sides changed (none when they removed it), and lists it beside the
    /// default's.
    fn keep_yours(&mut self, yours: Option<&String>, default: Option<&String>) {
        if let Some(rule) = yours {
            self.rules.push(rule.clone());
        }
        self.kept_rules.push(KeptRule { yours: yours.cloned(), default: default.cloned() });
    }
}
