//! Merging edited rules onto a new default at app start: what is saved and recorded, once per default, and restoring.

use super::*;

const KEYCHAIN: &str = "- Keep every token in the macOS keychain.";

/// The default before the current one, with the user's keychain hint added at its end.
fn with_keychain_hint() -> (Connection, std::path::PathBuf) {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", &format!("{}\n{KEYCHAIN}\n", PAST[PAST.len() - 1].trim_end())).unwrap();
    (c, dir)
}

#[test]
fn an_added_line_is_kept_on_the_new_default_and_the_notice_shows() {
    let (c, dir) = with_keychain_hint();
    sync(&c, &dir).unwrap();
    let saved = rules(&c).unwrap();
    assert_eq!(saved, format!("{}\n{KEYCHAIN}", tmux::DEFAULT_RULES));
    assert_eq!(std::fs::read_to_string(dir.join("rules.md")).unwrap(), saved);
    let update = last_update(&c).unwrap().expect("an update");
    assert!(!update.seen);
    assert!(!update.incoming_rules.is_empty());
    assert_eq!(update.replaced_rules, format!("{}\n{KEYCHAIN}\n", PAST[PAST.len() - 1].trim_end()));
    assert_eq!(db::get_setting(&c, CHOSEN_FOR).unwrap().as_deref(), Some(tmux::DEFAULT_RULES));
}

#[test]
fn a_rule_the_user_removed_stays_removed() {
    let (c, dir) = setup();
    let past = &[PAST[PAST.len() - 1]];
    let removed = "- Prefer `jq` for JSON; `python3` is fine for batch work or something awkward in `jq`.\n";
    assert!(past[0].contains(removed));
    db::set_setting(&c, "rules", &past[0].replace(removed, "")).unwrap();
    // A new default that rewords that rule.
    let reworded = "- Prefer `jq` for JSON; `python3` is fine for batch work.";
    let last_code_rule = tmux::DEFAULT_RULES.lines().find(|l| l.starts_with("- When you add a dependency")).unwrap();
    let current = tmux::DEFAULT_RULES.replace(last_code_rule, &format!("{last_code_rule}\n{reworded}"));
    sync_to_default(&c, &dir, past, &current).unwrap();
    let saved = rules(&c).unwrap();
    assert_eq!(saved, tmux::DEFAULT_RULES, "{saved}");
    assert_eq!(last_update(&c).unwrap().unwrap().kept_rules, [KeptRule { yours: None, default: Some(reworded.into()) }]);
}

#[test]
fn a_rule_both_sides_changed_keeps_the_users_version_and_is_listed_as_kept() {
    let (c, dir) = setup();
    let past = PAST[PAST.len() - 1];
    let yours = "- Never commit directly to the default branch, and never push to it, not even a typo fix.";
    db::set_setting(&c, "rules", &past.replace("- Never commit directly to the default branch, and never push to it.", yours)).unwrap();
    sync(&c, &dir).unwrap();
    let saved = rules(&c).unwrap();
    assert!(saved.contains(yours) && !saved.contains("- Never commit or push to the default branch."), "{saved}");
    let kept = last_update(&c).unwrap().unwrap().kept_rules;
    assert_eq!(kept, [KeptRule { yours: Some(yours.into()), default: Some("- Never commit or push to the default branch.".into()) }]);
}

#[test]
fn the_merge_is_done_once_per_default() {
    let (c, dir) = with_keychain_hint();
    sync(&c, &dir).unwrap();
    restore_rules_before_update(&c, &dir).unwrap();
    sync(&c, &dir).unwrap();
    assert!(rules(&c).unwrap().starts_with(PAST[PAST.len() - 1].trim_end()));
    assert_eq!(last_update(&c).unwrap(), None);
}

#[test]
fn a_user_who_chose_for_the_current_default_is_left_alone() {
    let (c, dir) = with_keychain_hint();
    db::set_setting(&c, CHOSEN_FOR, tmux::DEFAULT_RULES).unwrap();
    sync(&c, &dir).unwrap();
    assert!(rules(&c).unwrap().starts_with(PAST[PAST.len() - 1].trim_end()));
    // The next default merges again.
    db::set_setting(&c, CHOSEN_FOR, PAST[PAST.len() - 1]).unwrap();
    sync(&c, &dir).unwrap();
    assert!(rules(&c).unwrap().contains(tmux::DEFAULT_RULES.lines().nth(3).unwrap()));
}

#[test]
fn seeing_the_notice_keeps_the_update() {
    let (c, dir) = with_keychain_hint();
    sync(&c, &dir).unwrap();
    mark_update_seen(&c).unwrap();
    let update = last_update(&c).unwrap().unwrap();
    assert!(update.seen && !update.incoming_rules.is_empty());
}

#[test]
fn restoring_brings_back_the_replaced_rules_after_a_later_save() {
    let (c, dir) = with_keychain_hint();
    let before = rules(&c).unwrap();
    sync(&c, &dir).unwrap();
    save(&c, &dir, "Be brief.").unwrap();
    assert_eq!(restore_rules_before_update(&c, &dir).unwrap(), before);
    assert_eq!(rules(&c).unwrap(), before);
    assert_eq!(std::fs::read_to_string(dir.join("rules.md")).unwrap(), before);
    assert_eq!(previous(&c).as_deref(), Some("Be brief."));
    assert_eq!(restore_rules_before_update(&c, &dir), Err("There is no rules update to undo.".into()));
}

#[test]
fn a_merge_that_cannot_write_its_file_leaves_everything_as_it_was() {
    let (c, dir) = with_keychain_hint();
    let before = rules(&c);
    assert!(sync(&c, &dir.join("no-such-folder")).is_err());
    assert_eq!(rules(&c), before);
    assert_eq!(last_update(&c).unwrap(), None);
    assert_eq!(db::get_setting(&c, CHOSEN_FOR).unwrap(), None);
}

#[test]
fn running_agents_keep_the_rules_they_started_with() {
    let (c, dir) = with_keychain_hint();
    // Each agent gets a copy of the rules when it starts (queue/start_worker.rs).
    std::fs::write(dir.join("worker-rules-7.md"), "the rules it started with").unwrap();
    sync(&c, &dir).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("worker-rules-7.md")).unwrap(), "the rules it started with");
}
