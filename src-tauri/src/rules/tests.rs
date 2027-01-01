use super::*;

mod merging;
mod saving;

fn setup() -> (Connection, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("harness-rules-test-{}", std::thread::current().name().unwrap_or("t").replace("::", "-")));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    (db::open(":memory:").unwrap(), dir)
}

fn rules(c: &Connection) -> Option<String> {
    db::get_setting(c, "rules").unwrap()
}

fn previous(c: &Connection) -> Option<String> {
    db::get_setting(c, PREVIOUS_RULES).unwrap()
}

/// A database holding rules of the user's own, and the folder `rules.md` goes in.
fn edited() -> (Connection, std::path::PathBuf) {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", "# Rules\n- Never push to main.").unwrap();
    (c, dir)
}

#[test]
fn unset_stays_unset() {
    let (c, dir) = setup();
    sync(&c, &dir).unwrap();
    assert_eq!(rules(&c), None);
    assert_eq!(last_update(&c).unwrap(), None);
}

#[test]
fn the_default_is_left_alone() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", &format!("{}\n", tmux::DEFAULT_RULES)).unwrap();
    sync(&c, &dir).unwrap();
    assert_eq!(rules(&c), Some(format!("{}\n", tmux::DEFAULT_RULES)));
    assert_eq!(last_update(&c).unwrap(), None);
}

#[test]
fn a_past_default_is_replaced_with_no_notice() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", &format!("{}\n", PAST[0])).unwrap();
    sync(&c, &dir).unwrap();
    assert_eq!(rules(&c).as_deref(), Some(tmux::DEFAULT_RULES));
    assert_eq!(std::fs::read_to_string(dir.join("rules.md")).unwrap(), tmux::DEFAULT_RULES);
    assert_eq!(previous(&c), Some(format!("{}\n", PAST[0])));
    assert_eq!(last_update(&c).unwrap(), None);
}

#[test]
fn the_default_just_replaced_is_replaced() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", PAST[PAST.len() - 1]).unwrap();
    sync(&c, &dir).unwrap();
    assert_eq!(rules(&c).as_deref(), Some(tmux::DEFAULT_RULES));
}

#[test]
fn rules_written_from_scratch_are_left_alone_with_no_notice() {
    let (c, dir) = edited();
    sync(&c, &dir).unwrap();
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main."));
    assert_eq!(last_update(&c).unwrap(), None);
    assert!(!dir.join("rules.md").exists());
}

#[test]
fn past_defaults_are_distinct_from_the_current_one() {
    assert!(PAST.iter().all(|p| p.trim_end() != tmux::DEFAULT_RULES.trim_end() && !p.starts_with("<!--")));
}
