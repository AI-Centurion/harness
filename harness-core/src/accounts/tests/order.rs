//! Pausing, switch thresholds and Automatic's order.

use super::*;

#[test]
fn a_paused_account_leaves_the_order_but_not_the_full_list() {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["a".into(), "b".into()]).unwrap();
    set_paused(&c, "a", true).unwrap();
    assert_eq!(order(&c).unwrap(), [MAIN, "b"]);
    assert_eq!(claude_order(&c).unwrap(), [MAIN, "a", "b"]);
    assert!(set_paused(&c, MAIN, true).is_err());
    set_paused(&c, "a", false).unwrap();
    assert_eq!(order(&c).unwrap(), [MAIN, "a", "b"]);
}

#[test]
fn automatic_moves_on_from_an_account_at_its_switch_threshold_95_by_default() {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["a".into(), "b".into()]).unwrap();
    usage_at(&c, &[(MAIN, 94.0)]);
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), MAIN);
    assert!(!at_threshold(&c, MAIN, crate::usage::now()).unwrap());
    usage_at(&c, &[(MAIN, 95.0)]);
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), "a");
    assert!(at_threshold(&c, MAIN, crate::usage::now()).unwrap());
    usage_at(&c, &[(MAIN, 96.0), ("a", 50.0)]);
    set_threshold(&c, MAIN, 98.0).unwrap();
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), MAIN);
    set_threshold(&c, MAIN, 80.0).unwrap();
    set_threshold(&c, "a", 40.0).unwrap();
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), "b");
}

#[test]
fn automatic_skips_an_account_at_its_threshold_though_an_older_reading_was_saved_after() {
    use crate::usage::{record, Window};
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["nick".into(), "home".into()]).unwrap();
    // The main login, first in the order, is at its threshold too.
    set_threshold(&c, MAIN, 1.0).unwrap();
    set_threshold(&c, "nick", 80.0).unwrap();
    let later = crate::usage::now() + 1000;
    let weekly = |percent| Window {
        percent: Some(percent),
        resets: Some(later),
    };
    record(&c, MAIN, weekly(5.0), Window::default(), 1).unwrap();
    record(&c, "nick", Window::default(), weekly(80.0), 2_000).unwrap();
    record(&c, "nick", Window::default(), weekly(79.0), 1_000).unwrap();
    assert!(at_threshold(&c, "nick", crate::usage::now()).unwrap());
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), "home");
}

#[test]
fn a_switch_threshold_is_kept_to_1_to_100_and_only_for_a_claude_account() {
    let c = with_deepseek();
    assert_eq!(
        all_thresholds(&c).unwrap(),
        HashMap::from([(MAIN.into(), 95.0), ("a".into(), 95.0)])
    );
    set_threshold(&c, MAIN, 150.0).unwrap();
    set_threshold(&c, "a", 0.0).unwrap();
    assert_eq!(
        all_thresholds(&c).unwrap(),
        HashMap::from([(MAIN.into(), 100.0), ("a".into(), 1.0)])
    );
    set_threshold(&c, "a", 72.5).unwrap();
    assert_eq!(thresholds(&c).unwrap().of("a"), 72.5);
    assert_eq!(
        set_threshold(&c, "ds", 90.0),
        Err("There is no Claude account named ds.".into())
    );
    assert_eq!(
        set_threshold(&c, "nobody", 90.0),
        Err("There is no Claude account named nobody.".into())
    );
    assert_eq!(
        set_threshold(&c, "a", f64::NAN),
        Err("Give the switch threshold as a percent from 1 to 100.".into())
    );
    assert_eq!(thresholds(&c).unwrap().of("a"), 72.5);
}

#[test]
fn removing_an_account_forgets_its_switch_threshold() {
    let c = with_deepseek();
    set_threshold(&c, "a", 80.0).unwrap();
    fake_security(0);
    remove(&c, "a").unwrap();
    assert_eq!(thresholds(&c).unwrap(), Thresholds::default());
}

#[test]
fn automatics_order_holds_every_unpaused_account_deepseek_included_in_settings_order() {
    let c = with_deepseek();
    assert_eq!(order(&c).unwrap(), [MAIN, "a", "ds"]);
    assert_eq!(claude_order(&c).unwrap(), [MAIN, "a"]);
    set_paused(&c, "ds", true).unwrap();
    assert_eq!(order(&c).unwrap(), [MAIN, "a"]);
    set_paused(&c, "ds", false).unwrap();
    set_paused(&c, "a", true).unwrap();
    assert_eq!(order(&c).unwrap(), [MAIN, "ds"]);
}

#[test]
fn automatic_moves_on_to_a_deepseek_account_which_never_reaches_a_threshold() {
    let c = with_deepseek();
    usage_at(&c, &[]);
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), MAIN);
    usage_at(&c, &[(MAIN, 96.0), ("a", 99.0)]);
    assert_eq!(pick(&c, Some(AUTO)).unwrap(), "ds");
    // Chosen for a project by name, it is the one the project runs on.
    assert_eq!(pick(&c, Some("ds")).unwrap(), "ds");
    set_paused(&c, "ds", true).unwrap();
    assert_ne!(pick(&c, Some(AUTO)).unwrap(), "ds");
}

#[test]
fn saved_accounts_carry_their_kind_and_a_name_without_one_is_claude() {
    let c = with_deepseek();
    assert_eq!(
        saved(&c).unwrap(),
        [
            Saved {
                name: "a".into(),
                kind: Kind::Claude
            },
            Saved {
                name: "ds".into(),
                kind: Kind::DeepSeek
            }
        ]
    );
    assert_eq!(kind(&c, MAIN).unwrap(), Kind::Claude);
    assert_eq!(kind(&c, "a").unwrap(), Kind::Claude);
    assert_eq!(kind(&c, "ds").unwrap(), Kind::DeepSeek);
    // Only DeepSeek accounts are written down; forgetting one makes the name Claude again.
    assert_eq!(
        db::get_setting(&c, KINDS).unwrap().as_deref(),
        Some(r#"{"ds":"deepseek"}"#)
    );
    set_kind(&c, "ds", None).unwrap();
    assert_eq!(kind(&c, "ds").unwrap(), Kind::Claude);
    assert_eq!(db::get_setting(&c, KINDS).unwrap().as_deref(), Some("{}"));
    db::set_setting(&c, KINDS, "not json").unwrap();
    assert!(kinds(&c).is_err());
}
