use super::*;

mod choices;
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

/// A database holding rules of the user's own, and the folder `rules.md` goes in.
fn edited() -> (Connection, std::path::PathBuf) {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", "# Rules\n- Never push to main.").unwrap();
    (c, dir)
}

#[test]
fn unset_stays_unset() {
    let (c, dir) = setup();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert_eq!(rules(&c), None);
    assert!(!pending(&c).unwrap());
    assert_eq!(db::get_setting(&c, TALK_FOR).unwrap(), None);
}

#[test]
fn the_default_is_left_alone() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", &format!("{}\n", tmux::DEFAULT_RULES)).unwrap();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert_eq!(rules(&c), Some(format!("{}\n", tmux::DEFAULT_RULES)));
    assert!(!pending(&c).unwrap());
}

#[test]
fn a_past_default_is_replaced() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", &format!("{}\n", PAST[0])).unwrap();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert_eq!(rules(&c).as_deref(), Some(tmux::DEFAULT_RULES));
    assert_eq!(std::fs::read_to_string(dir.join("rules.md")).unwrap(), tmux::DEFAULT_RULES);
    assert_eq!(previous(&c).unwrap(), Some(format!("{}\n", PAST[0])));
    assert!(!pending(&c).unwrap());
}

#[test]
fn the_default_just_replaced_is_replaced() {
    let (c, dir) = setup();
    db::set_setting(&c, "rules", PAST[PAST.len() - 1]).unwrap();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert_eq!(rules(&c).as_deref(), Some(tmux::DEFAULT_RULES));
}

#[test]
fn the_talk_shows_both_texts_and_the_diff() {
    let (c, dir) = edited();
    let text = sync(&c, &dir, true).unwrap().expect("a conversation");
    assert!(text.contains("--- Your rules\n+++ New default\n"), "{text}");
    assert!(text.contains("-- Never push to main."), "{text}");
    assert!(text.contains("# Rules\n- Never push to main.\n"), "{text}");
    assert!(text.contains(tmux::DEFAULT_RULES.trim_end()), "{text}");
    assert!(!text.contains("{{"), "{text}");
    assert_eq!(db::get_setting(&c, RULES_SHOWN).unwrap().as_deref(), Some("# Rules\n- Never push to main."));
}

#[test]
fn one_talk_is_opened_per_default_and_the_update_stays_pending() {
    let (c, dir) = edited();
    assert!(sync(&c, &dir, true).unwrap().is_some());
    // The conversation did not start: the next start tries again.
    assert!(sync(&c, &dir, true).unwrap().is_some());
    record_talk(&c, 7).unwrap();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert!(pending(&c).unwrap());
    assert_eq!(rules(&c).as_deref(), Some("# Rules\n- Never push to main."));
}

#[test]
fn a_talk_an_older_version_opened_is_not_a_choice() {
    let (c, dir) = edited();
    db::set_setting(&c, TALK_FOR, tmux::DEFAULT_RULES).unwrap();
    assert_eq!(sync(&c, &dir, true).unwrap(), None);
    assert!(pending(&c).unwrap());
    assert_eq!(open_talk(&c).unwrap(), None);
}

#[test]
fn a_newer_default_makes_a_new_pending_update() {
    let (c, dir) = edited();
    db::set_setting(&c, CHOSEN_FOR, PAST[12]).unwrap();
    db::set_setting(&c, TALK_FOR, PAST[12]).unwrap();
    assert!(pending(&c).unwrap());
    assert!(sync(&c, &dir, true).unwrap().is_some());
}

#[test]
fn no_project_leaves_the_talk_for_later() {
    let (c, dir) = edited();
    assert_eq!(sync(&c, &dir, false).unwrap(), None);
    assert!(pending(&c).unwrap());
    assert_eq!(db::get_setting(&c, TALK_FOR).unwrap(), None);
    assert!(sync(&c, &dir, true).unwrap().is_some());
}

#[test]
fn the_open_talk_is_found_until_it_is_archived() {
    let (c, _) = edited();
    let project = db::create_project(&c, "Harness").unwrap();
    let item = db::add_conversation(&c, &project.id, "rules", &[], "chat").unwrap();
    record_talk(&c, item.id).unwrap();
    assert_eq!(open_talk(&c).unwrap().map(|i| i.id), Some(item.id));
    db::archive_queue_item(&c, item.id, false).unwrap();
    assert_eq!(open_talk(&c).unwrap(), None);
    assert_eq!(talk_project(&c), Some(project.id));
}

#[test]
fn no_open_talk_before_one_is_recorded() {
    let (c, _) = edited();
    assert_eq!(open_talk(&c).unwrap(), None);
    assert_eq!(talk_project(&c), None);
}

#[test]
fn the_talk_opens_in_the_project_holding_harness_else_the_first_one_shown() {
    let (c, _) = setup();
    let project = |name: &str, folder: &str| {
        let p = db::create_project(&c, name).unwrap();
        db::add_project_context(&c, &p.id, folder).unwrap();
        p.id
    };
    let archived = project("Old", "/code/harness");
    db::archive_project(&c, &archived).unwrap();
    project("Site", "/code/site");
    assert!(talk_project(&c).is_some_and(|p| p != archived));
    // A plain project on either side, so only its folder picks the one that holds Harness.
    let renamed = project("Tools", "/code/harness-harness");
    project("Web", "/code/web");
    assert_eq!(talk_project(&c), Some(renamed.clone()));
    db::archive_project(&c, &renamed).unwrap();
    let harness = project("Tools 2", "/code/harness");
    project("Zed", "/code/zed");
    assert_eq!(talk_project(&c), Some(harness));
}

#[test]
fn past_defaults_are_distinct_from_the_current_one() {
    assert!(PAST.iter().all(|p| p.trim_end() != tmux::DEFAULT_RULES.trim_end() && !p.starts_with("<!--")));
}
