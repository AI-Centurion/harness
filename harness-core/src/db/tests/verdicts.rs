use super::*;

#[test]
fn saved_rules_for_an_orchestrator_are_deleted_and_others_kept() {
    let conn = open(":memory:").unwrap();
    set_setting(
        &conn,
        "rules",
        "# Rules\nYou are the Orchestrator: the session the user talks to.",
    )
    .unwrap();
    forget_orchestrator_rules(&conn).unwrap();
    assert_eq!(get_setting(&conn, "rules").unwrap(), None);
    set_setting(&conn, "rules", "# Rules\nNever push to main.").unwrap();
    forget_orchestrator_rules(&conn).unwrap();
    assert_eq!(
        get_setting(&conn, "rules").unwrap().as_deref(),
        Some("# Rules\nNever push to main.")
    );
}

#[test]
fn a_new_head_replaces_the_verdict() {
    let conn = open(":memory:").unwrap();
    save_verdict(&conn, "/r", 7, "aaa", true, "Small.").unwrap();
    save_verdict(&conn, "/r", 7, "bbb", false, "Schema.").unwrap();
    save_verdict(&conn, "/r", 8, "ccc", true, "Small.").unwrap();
    let mut v = verdicts(&conn).unwrap();
    v.sort_by_key(|v| v.number);
    let got: Vec<_> = v
        .iter()
        .map(|v| {
            (
                v.number,
                v.head.as_str(),
                v.yes,
                v.reason.as_str(),
                v.age < 5,
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (7, "bbb", false, "Schema.", true),
            (8, "ccc", true, "Small.", true)
        ]
    );
    delete_verdict(&conn, "/r", 7).unwrap();
    assert_eq!(verdicts(&conn).unwrap().len(), 1);
}

#[test]
fn a_saved_pr_view_is_replaced_by_the_next_and_deleted() {
    let conn = open(":memory:").unwrap();
    assert_eq!(pr_view(&conn, "/r", 7).unwrap(), None);
    save_pr_view(&conn, "/r", 7, "{\"a\":1}").unwrap();
    save_pr_view(&conn, "/r", 7, "{\"a\":2}").unwrap();
    save_pr_view(&conn, "/s", 7, "{\"a\":3}").unwrap();
    assert_eq!(
        pr_view(&conn, "/r", 7).unwrap().as_deref(),
        Some("{\"a\":2}")
    );
    delete_pr_view(&conn, "/r", 7).unwrap();
    assert_eq!(pr_view(&conn, "/r", 7).unwrap(), None);
    assert!(pr_view(&conn, "/s", 7).unwrap().is_some());
}
