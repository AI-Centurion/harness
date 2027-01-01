//! What one side of a merge (the user's rules, or the new default) did to each rule of the base: kept it, removed it,
//! reworded it, or added rules next to it.

use std::collections::HashSet;
use std::ops::Range;

use similar::{capture_diff_slices, Algorithm, DiffTag};

/// Two rules with at least this share of their words in common (Dice coefficient) count as one rule reworded, not one
/// removed and another added. Rewording one clause keeps well above it; a rule on another subject shares little beyond
/// "the" and "to".
const REWORDED_MIN_SHARED_WORDS: f64 = 0.5;

/// What became of one rule of the base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RuleFate {
    Kept,
    Removed,
    Reworded(String),
}

/// One side's changes to the base.
pub(super) struct SideChanges {
    /// What became of each base rule, by its index.
    pub(super) fates: Vec<RuleFate>,
    /// The rules added right before each base rule, by its index; the last entry holds those added after all of them.
    pub(super) added: Vec<Vec<String>>,
}

/// Compares `side` with `base`, rule by rule. A rule added in place of removed ones is placed before them, not after,
/// so it stays ahead of what the other side added after them.
pub(super) fn side_changes(base: &[String], side: &[String]) -> SideChanges {
    let mut changes = SideChanges { fates: vec![RuleFate::Kept; base.len()], added: vec![Vec::new(); base.len() + 1] };
    for (old, new) in changed_ranges(base, side) {
        let pairs = reworded_pairs(&base[old.clone()], &side[new.clone()]);
        let (mut next_old, mut next_new) = (old.start, new.start);
        for i in old.clone() {
            changes.fates[i] = RuleFate::Removed;
        }
        for (i, j) in pairs.into_iter().map(|(i, j)| (old.start + i, new.start + j)) {
            changes.added[next_old].extend(side[next_new..j].iter().cloned());
            changes.fates[i] = RuleFate::Reworded(side[j].clone());
            (next_old, next_new) = (i + 1, j + 1);
        }
        changes.added[next_old].extend(side[next_new..new.end].iter().cloned());
    }
    changes
}

/// The ranges of base and side that differ, each run of changes as one pair of ranges. A change starting where the
/// last one ended in the base continues its run: an unchanged stretch between them would hold at least one rule.
fn changed_ranges(base: &[String], side: &[String]) -> Vec<(Range<usize>, Range<usize>)> {
    let mut ranges: Vec<(Range<usize>, Range<usize>)> = Vec::new();
    for op in capture_diff_slices(Algorithm::Myers, base, side) {
        let (tag, old, new) = op.as_tag_tuple();
        if tag == DiffTag::Equal {
            continue;
        }
        match ranges.last_mut() {
            Some(last) if last.0.end == old.start => *last = (last.0.start..old.end, last.1.start..new.end),
            _ => ranges.push((old, new)),
        }
    }
    ranges
}

/// The pairs (old index, new index) of rules in a changed range that are one rule reworded, in order, chosen so their
/// shared words add up to the most.
fn reworded_pairs(old: &[String], new: &[String]) -> Vec<(usize, usize)> {
    let similarity = |i: usize, j: usize| Some(shared_words(&old[i], &new[j])).filter(|s| *s >= REWORDED_MIN_SHARED_WORDS);
    // best[i][j]: the most shared words pairing old[i..] with new[j..].
    let mut best = vec![vec![0.0; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            let paired = similarity(i, j).map_or(f64::MIN, |s| s + best[i + 1][j + 1]);
            best[i][j] = paired.max(best[i + 1][j]).max(best[i][j + 1]);
        }
    }
    let (mut pairs, mut i, mut j) = (Vec::new(), 0, 0);
    while i < old.len() && j < new.len() {
        if similarity(i, j).is_some_and(|s| s + best[i + 1][j + 1] == best[i][j]) {
            pairs.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if best[i + 1][j] == best[i][j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

/// The Dice coefficient of the two rules' sets of words, ignoring case and punctuation: 1 for the same words, 0 for
/// none in common. Two rules without words, such as blank lines, give NaN, which is below any threshold.
fn shared_words(a: &str, b: &str) -> f64 {
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<HashSet<_>>();
    let (a, b) = (words(a), words(b));
    2.0 * a.intersection(&b).count() as f64 / (a.len() + b.len()) as f64
}
