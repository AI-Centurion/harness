//! Saving and restoring the rules: the setting and `rules.md` together, and the previous text kept.

use super::*;

#[test]
fn saving_updates_the_setting_and_the_file_and_keeps_the_previous_rules() {
    let (c, dir) = edited();
    save(&c, &dir, "Be brief.").unwrap();
    assert_eq!(rules(&c).as_deref(), Some("Be brief."));
    assert_eq!(std::fs::read_to_string(dir.join("rules.md")).unwrap(), "Be brief.");
    assert_eq!(previous(&c).unwrap().as_deref(), Some("# Rules\n- Never push to main."));
}

#[test]
fn saving_the_same_rules_keeps_the_backup() {
    let (c, dir) = edited();
    save(&c, &dir, "Be brief.").unwrap();
    save(&c, &dir, "Be brief.\n").unwrap();
    assert_eq!(previous(&c).unwrap().as_deref(), Some("# Rules\n- Never push to main."));
}

#[test]
fn restoring_brings_back_the_previous_rules() {
    let (c, dir) = edited();
    save(&c, &dir, "Be brief.").unwrap();
    assert_eq!(restore(&c, &dir).unwrap(), "# Rules\n- Never push to main.");
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main."));
    assert_eq!(std::fs::read_to_string(dir.join("rules.md")).unwrap(), "# Rules\n- Never push to main.");
    assert_eq!(previous(&c).unwrap().as_deref(), Some("Be brief."));
}

#[test]
fn restoring_without_previous_rules_is_refused() {
    let (c, dir) = edited();
    assert_eq!(restore(&c, &dir), Err("There are no previous rules to restore.".into()));
}

#[test]
fn a_file_that_cannot_be_written_leaves_the_settings_as_they_were() {
    let (c, dir) = edited();
    let missing = dir.join("no-such-folder");
    assert!(save(&c, &missing, "Be brief.").is_err());
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main."));
    assert_eq!(previous(&c).unwrap(), None);
}
