//! The account selected for Automatic in the sidebar, and the record of Automatic's last account change.

use super::*;

#[test]
fn automatic_starts_on_the_selected_account_until_its_threshold_then_forgets_it() {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["a".into(), "b".into()]).unwrap();
    select(&c, "b").unwrap();
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), "b");
    assert_eq!(pick(&c, Some("a")).unwrap(), "a");
    usage_at(&c, &[("b", 95.0)]);
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), MAIN);
    usage_at(&c, &[]);
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), MAIN);
}

#[test]
fn an_unknown_paused_or_at_threshold_account_cannot_be_selected() {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["a".into(), "b".into()]).unwrap();
    set_paused(&c, "a", true).unwrap();
    usage_at(&c, &[("b", 99.0)]);
    for name in ["nobody", "a", "b"] {
        assert!(select(&c, name).unwrap_err().starts_with(&format!("{name} cannot be selected.")));
    }
    assert_eq!(unselectable_reason(&c, MAIN, crate::usage::now()).unwrap(), None);
}

#[test]
fn pausing_or_removing_the_selected_account_forgets_it() {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["a".into(), "b".into()]).unwrap();
    select(&c, "a").unwrap();
    set_paused(&c, "a", true).unwrap();
    set_paused(&c, "a", false).unwrap();
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), MAIN);
    select(&c, "b").unwrap();
    clear_selection(&c, "b").unwrap();
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), MAIN);
}

#[test]
fn github_runners_on_automatic_try_the_selected_account_first() {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["a".into(), "b".into()]).unwrap();
    select(&c, "b").unwrap();
    let names: Vec<String> = github_runner_accounts(&c, "p").unwrap().into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["b", MAIN, "a"]);
}

#[test]
fn the_first_account_recorded_is_no_change_and_a_later_one_is() {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["a".into()]).unwrap();
    assert_eq!(automatic_account(&c, 100).unwrap(), AutomaticAccount { name: MAIN.into(), changed_at: None });
    assert_eq!(automatic_account(&c, 200).unwrap().changed_at, None);
    usage_at(&c, &[(MAIN, 100.0)]);
    assert_eq!(automatic_account(&c, 300).unwrap(), AutomaticAccount { name: "a".into(), changed_at: Some(300) });
    assert_eq!(automatic_account(&c, 400).unwrap().changed_at, Some(300));
}
