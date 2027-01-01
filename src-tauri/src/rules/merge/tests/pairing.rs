//! What one side did to each rule of the base: which rules it kept, removed or reworded, and where it added rules.

use super::super::side_changes::{side_changes, RuleFate, SideChanges};
use RuleFate::*;

fn rules(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| l.to_string()).collect()
}

fn changes(base: &[&str], side: &[&str]) -> SideChanges {
    side_changes(&rules(base), &rules(side))
}

fn added(changes: &SideChanges) -> Vec<Vec<&str>> {
    changes.added.iter().map(|a| a.iter().map(String::as_str).collect()).collect()
}

#[test]
fn a_change_after_an_unchanged_rule_is_a_run_of_its_own() {
    let c = changes(&["- Alpha.", "- Bravo.", "- Charlie.", "- Delta."], &["- Alpha.", "- Charlie.", "- Xray yankee."]);
    assert_eq!(c.fates, [Kept, Removed, Kept, Removed]);
    assert_eq!(added(&c), [vec![], vec![], vec![], vec!["- Xray yankee."], vec![]]);
}

#[test]
fn rules_sharing_half_their_words_are_one_rule_reworded() {
    let c = changes(&["- Keep replies."], &["- Keep code."]);
    assert_eq!(c.fates, [Reworded("- Keep code.".into())]);
    assert_eq!(added(&c), [Vec::<&str>::new(), vec![]]);
}

#[test]
fn rules_sharing_fewer_than_half_their_words_are_one_removed_and_one_added() {
    let c = changes(&["- Keep replies short."], &["- Keep secrets in the keychain."]);
    assert_eq!(c.fates, [Removed]);
    assert_eq!(added(&c), [vec!["- Keep secrets in the keychain."], vec![]]);
}

#[test]
fn each_reworded_rule_in_a_run_is_paired_with_its_own_new_version() {
    let base = ["# Rules", "- Never push to main.", "- Be kind to everyone.", "- Write tests first.", "# End"];
    let side = ["# Rules", "- Never push to main or release.", "- Sign every commit.", "- Write tests first, always.", "# End"];
    let c = changes(&base, &side);
    assert_eq!(c.fates, [Kept, Reworded(side[1].into()), Removed, Reworded(side[3].into()), Kept]);
    assert_eq!(added(&c), [vec![], vec![], vec!["- Sign every commit."], vec![], vec![], vec![]]);
}

#[test]
fn a_new_version_is_paired_with_the_old_rule_closest_to_it() {
    let side = ["- Keep replies short and plain, always."];
    let c = changes(&["- Keep replies short.", "- Keep replies short and plain."], &side);
    assert_eq!(c.fates, [Removed, Reworded(side[0].into())]);
}

#[test]
fn pairs_keep_their_order_and_take_the_most_shared_words() {
    let base = ["- Alpha bravo charlie delta.", "- Echo foxtrot golf."];
    let side = ["- Echo foxtrot golf hotel.", "- Alpha bravo charlie delta echo."];
    let c = changes(&base, &side);
    assert_eq!(c.fates, [Reworded(side[1].into()), Removed]);
    assert_eq!(added(&c), [vec!["- Echo foxtrot golf hotel."], vec![], vec![]]);
}
