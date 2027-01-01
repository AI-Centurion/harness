//! The user's choices in the rules conversation: which ones end the pending update, and what each saves.

use super::*;

/// Rules of the user's own, with the rules conversation opened and shown them.
fn talking() -> (Connection, std::path::PathBuf) {
    let (c, dir) = edited();
    sync(&c, &dir, true).unwrap().expect("a conversation");
    record_talk(&c, 7).unwrap();
    (c, dir)
}

#[test]
fn using_the_default_saves_it_and_ends_the_update() {
    let (c, dir) = talking();
    choose(&c, &dir, RulesChoice::UseDefault).unwrap();
    assert_eq!(rules(&c).as_deref(), Some(tmux::DEFAULT_RULES));
    assert_eq!(std::fs::read_to_string(dir.join("rules.md")).unwrap(), tmux::DEFAULT_RULES);
    assert!(!pending(&c).unwrap());
}

#[test]
fn keeping_the_rules_ends_the_update_and_changes_nothing() {
    let (c, dir) = talking();
    choose(&c, &dir, RulesChoice::KeepMine).unwrap();
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main."));
    assert_eq!(previous(&c).unwrap(), None);
    assert!(!pending(&c).unwrap());
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
}

#[test]
fn saving_a_merged_text_ends_the_update() {
    let (c, dir) = talking();
    choose(&c, &dir, RulesChoice::Save("# Rules\n- Never push to main.\n- Be brief.".into())).unwrap();
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main.\n- Be brief."));
    assert!(!pending(&c).unwrap());
}

#[test]
fn restoring_after_a_choice_keeps_the_update_handled() {
    let (c, dir) = talking();
    choose(&c, &dir, RulesChoice::UseDefault).unwrap();
    choose(&c, &dir, RulesChoice::Restore).unwrap();
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main."));
    assert!(!pending(&c).unwrap());
}

#[test]
fn an_empty_text_is_refused() {
    let (c, dir) = talking();
    assert_eq!(choose(&c, &dir, RulesChoice::Save(" \n".into())), Err("The rules text is empty.".into()));
    assert!(pending(&c).unwrap());
}

#[test]
fn rules_changed_in_settings_since_the_talk_read_them_are_not_overwritten() {
    let (c, dir) = talking();
    db::set_setting(&c, "rules", "# Rules\n- Never push to main.\n- Use tabs.").unwrap();
    let refused = choose(&c, &dir, RulesChoice::UseDefault).unwrap_err();
    assert!(refused.contains("- Use tabs."), "{refused}");
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main.\n- Use tabs."));
    assert!(pending(&c).unwrap());
    // Once the agent has the new rules and the user agrees again, the save goes through.
    choose(&c, &dir, RulesChoice::UseDefault).unwrap();
    assert!(!pending(&c).unwrap());
}

#[test]
fn only_the_rules_talk_can_save_a_text() {
    let (c, dir) = edited();
    assert!(choose(&c, &dir, RulesChoice::Save("Be brief.".into())).is_err());
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main."));
}
