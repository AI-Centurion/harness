use super::*;

fn setup() -> (Connection, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "harness-rules-test-{}",
        std::thread::current()
            .name()
            .unwrap_or("t")
            .replace("::", "-")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    (db::open(":memory:").unwrap(), dir)
}

fn rules(c: &Connection) -> Option<String> {
    db::get_setting(c, "rules").unwrap()
}

#[test]
fn unset_stays_unset() {
    let (c, dir) = setup();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert_eq!(rules(&c), None);
    assert_eq!(db::get_setting(&c, TALK_FOR).unwrap(), None);
}

#[test]
fn the_default_is_left_alone() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", &format!("{}\n", tmux::DEFAULT_RULES)).unwrap();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert_eq!(rules(&c), Some(format!("{}\n", tmux::DEFAULT_RULES)));
}

#[test]
fn a_past_default_is_replaced() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", &format!("{}\n", PAST[0])).unwrap();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert_eq!(rules(&c).as_deref(), Some(tmux::DEFAULT_RULES));
    assert_eq!(
        std::fs::read_to_string(dir.join("rules.md")).unwrap(),
        tmux::DEFAULT_RULES
    );
}

#[test]
fn the_default_just_replaced_is_replaced() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", PAST[PAST.len() - 1]).unwrap();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert_eq!(rules(&c).as_deref(), Some(tmux::DEFAULT_RULES));
}

#[test]
fn edited_rules_get_one_talk() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", "# Rules\n- Never push to main.").unwrap();
    let text = sync(&c, &dir, true).unwrap().expect("a conversation");
    assert!(text.contains("--- Your rules\n+++ New default\n"), "{text}");
    assert!(text.contains("-- Never push to main."), "{text}");
    assert!(!text.contains("{{"), "{text}");
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main."));
}

#[test]
fn edited_rules_get_another_talk_for_a_newer_default() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", "# Rules\n- Never push to main.").unwrap();
    db::set_setting(&c, TALK_FOR, PAST[12]).unwrap();
    assert!(sync(&c, &dir, true).unwrap().is_some());
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
}

#[test]
fn no_project_leaves_the_talk_for_later() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", "# Rules\n- Never push to main.").unwrap();
    assert_eq!(sync(&c, &dir, false).unwrap(), None);
    assert_eq!(db::get_setting(&c, TALK_FOR).unwrap(), None);
    assert!(sync(&c, &dir, true).unwrap().is_some());
}

#[test]
fn past_defaults_are_distinct_from_the_current_one() {
    assert!(PAST
        .iter()
        .all(|p| p.trim_end() != tmux::DEFAULT_RULES.trim_end() && !p.starts_with("<!--")));
}
