use super::*;

const OLD: &str = "# Rules\n\n## Branches\n- Never push to main.\n- Open a draft pull request first.\n\n## Writing\n- Keep replies short.\n- Link every URL.\n";
const NEW: &str = "# Rules\n\n## Branches\n- Never commit or push to main.\n- Open a draft pull request first.\n- Merge the base branch before you report.\n\n## Writing\n- Keep replies short.\n- Write every URL as a link.\n";

fn merged(saved: &str) -> MergedRules {
    match merge_onto_default(saved, &[OLD], NEW) {
        MergeOutcome::Merged(m) => m,
        other => panic!("not merged: {other:?}"),
    }
}

#[test]
fn an_added_line_comes_along_with_the_new_default() {
    let m = merged(&OLD.replace("- Link every URL.\n", "- Link every URL.\n- Keep secrets in the macOS keychain.\n"));
    assert_eq!(m.text, format!("{NEW}- Keep secrets in the macOS keychain.\n"));
    assert_eq!(m.incoming_rules, ["- Never commit or push to main.", "- Merge the base branch before you report.", "- Write every URL as a link."]);
    assert_eq!(m.kept_rules, []);
}

#[test]
fn a_removed_rule_stays_removed() {
    let m = merged(&OLD.replace("- Open a draft pull request first.\n", ""));
    assert_eq!(m.text, NEW.replace("- Open a draft pull request first.\n", ""));
    assert_eq!(m.kept_rules, []);
}

#[test]
fn a_rule_both_sides_changed_keeps_the_users_version_and_lists_it() {
    let yours = "- Never push to main, not even for a typo.";
    let m = merged(&OLD.replace("- Never push to main.", yours));
    assert_eq!(m.text, NEW.replace("- Never commit or push to main.", yours));
    assert_eq!(m.kept_rules, [KeptRule { yours: Some(yours.into()), default: Some("- Never commit or push to main.".into()) }]);
    assert!(!m.incoming_rules.contains(&"- Never commit or push to main.".to_string()));
}

#[test]
fn a_rule_the_user_removed_stays_removed_though_the_default_reworded_it() {
    let m = merged(&OLD.replace("- Link every URL.\n", ""));
    assert_eq!(m.text, NEW.replace("- Write every URL as a link.\n", ""));
    assert_eq!(m.kept_rules, [KeptRule { yours: None, default: Some("- Write every URL as a link.".into()) }]);
}

#[test]
fn edits_to_neighbouring_rules_are_both_kept() {
    // The default rewords the first rule of Branches; the user rewords the second.
    let yours = "- Open a draft pull request at once.";
    let m = merged(&OLD.replace("- Open a draft pull request first.", yours));
    assert_eq!(m.text, NEW.replace("- Open a draft pull request first.", yours));
    assert_eq!(m.kept_rules, []);
}

#[test]
fn both_sides_adding_at_the_end_keeps_both() {
    let old = "- One.\n- Two.";
    let new = "- One.\n- Two.\n- Three from Harness.";
    let MergeOutcome::Merged(m) = merge_onto_default("- One.\n- Two.\n- Mine.", &[old], new) else { panic!() };
    assert_eq!(m.text, "- One.\n- Two.\n- Mine.\n- Three from Harness.");
    assert_eq!(m.incoming_rules, ["- Three from Harness."]);
}

#[test]
fn continuation_lines_belong_to_their_rule() {
    let old = "- One.\n- Two,\n  which goes on.";
    let new = "- One, reworded.\n- Two,\n  which goes on.";
    let MergeOutcome::Merged(m) = merge_onto_default("- One.\n- Two,\n  which goes on and on.", &[old], new) else { panic!() };
    assert_eq!(m.text, "- One, reworded.\n- Two,\n  which goes on and on.");
}

#[test]
fn rules_written_from_scratch_are_unrelated() {
    assert_eq!(merge_onto_default("# Mine\n- Use tabs.\n- Write tests first.", &[OLD], NEW), MergeOutcome::Unrelated);
    // One of the default's four rules left is too few to call it an edit of that default.
    let most_changed = OLD.replace("- Never push to main.", "- Use tabs.").replace("- Open a draft pull request first.", "- Be kind.").replace("- Keep replies short.", "- Rhyme.");
    assert_eq!(merge_onto_default(&most_changed, &[OLD], NEW), MergeOutcome::Unrelated);
}

#[test]
fn edits_on_the_current_default_are_left_alone() {
    let saved = format!("{NEW}- Mine.\n");
    assert_eq!(merge_onto_default(&saved, &[OLD], NEW), MergeOutcome::AlreadyOnCurrentDefault);
}

#[test]
fn the_closest_past_default_is_the_base() {
    let older = "# Rules\n- Something else entirely.\n";
    let m = match merge_onto_default(&format!("{OLD}- Mine.\n"), &[older, OLD], NEW) {
        MergeOutcome::Merged(m) => m,
        other => panic!("{other:?}"),
    };
    assert_eq!(m.text, format!("{NEW}- Mine.\n"));
}

#[test]
fn a_blank_default_shares_no_rule() {
    assert_eq!(merge_onto_default("- Mine.", &[""], ""), MergeOutcome::Unrelated);
}

#[test]
fn a_blank_line_the_default_adds_is_not_listed_as_incoming() {
    let MergeOutcome::Merged(m) = merge_onto_default("- One.\n- Two.\n- Mine.", &["- One.\n- Two."], "- One.\n- Two.\n\n## More\n- Three.") else { panic!() };
    assert_eq!(m.text, "- One.\n- Two.\n- Mine.\n\n## More\n- Three.");
    assert_eq!(m.incoming_rules, ["## More", "- Three."]);
}

#[test]
fn a_rule_the_user_reworded_stays_though_the_default_removed_it() {
    let old = "- One.\n- Two rules here.\n- Three.";
    let new = "- Four instead.\n- Three.";
    let yours = "- One.\n- Two rules here, always.\n- Three.";
    let MergeOutcome::Merged(m) = merge_onto_default(yours, &[old], new) else { panic!() };
    assert_eq!(m.text, "- Four instead.\n- Two rules here, always.\n- Three.");
    assert_eq!(m.kept_rules, [KeptRule { yours: Some("- Two rules here, always.".into()), default: None }]);
}

#[test]
fn defaults_without_a_list_count_their_non_blank_lines() {
    let old = "# Rules\n\nBe kind.\n\nBe brief.";
    let new = "# Rules\n\nBe kind.\n\nBe brief.\n\nBe exact.";
    assert_eq!(merge_onto_default("# Mine\n\nSomething else.\n\nOther.", &[old], new), MergeOutcome::Unrelated);
}

mod pairing;
mod splitting;
