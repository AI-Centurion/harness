use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use super::*;

fn memory_db() -> Db {
    Mutex::new(db::open(":memory:").unwrap())
}

fn set(db: &Db, key: &str, value: &str) {
    db::set_setting(&db.lock().unwrap(), key, value).unwrap();
}

/// Adds project `name` with the folder `/r/<name>` on the main login, not on Automatic; returns its id.
fn project(db: &Db, name: &str) -> String {
    let c = db.lock().unwrap();
    let p = db::create_project(&c, name).unwrap();
    db::add_project_context(&c, &p.id, &format!("/r/{name}")).unwrap();
    db::set_setting(&c, &db::automatic_key(&p.id), "0").unwrap();
    p.id
}

/// The live project with id `id`, as `run` reads it.
fn read(db: &Db, id: &str) -> db::Project {
    db::list_projects(&db.lock().unwrap(), false).unwrap().into_iter().find(|p| p.id == id).unwrap()
}

/// A new usage folder in which each account reported its five-hour and weekly percent (None for no figure), each
/// resetting `resets_in` seconds from now.
fn usage_with(reported: &[(&str, Option<f64>, Option<f64>)], resets_in: i64) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("harness-overnight-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    let resets_at = (usage::now() as i64 + resets_in) as u64;
    let window = |used: Option<f64>| used.map(|u| json!({"used_percentage": u, "resets_at": resets_at}));
    for (account, five_hour, weekly) in reported {
        usage::record(&dir, account, window(*five_hour), window(*weekly));
    }
    dir
}

fn weekly(account: &str, used: f64) -> PathBuf {
    usage_with(&[(account, None, Some(used))], 1000)
}

/// Open pull requests by folder; a folder not in `prs` has none, and `/r/broken` cannot be read.
fn prs_from(prs: HashMap<&'static str, Vec<Value>>) -> impl Fn(&Path) -> Result<Vec<Value>, String> {
    move |folder| match folder.to_str().unwrap() {
        "/r/broken" => Err("GitHub did not answer.".into()),
        f => Ok(prs.get(f).cloned().unwrap_or_default()),
    }
}

fn no_prs(_: &Path) -> Result<Vec<Value>, String> {
    Ok(vec![])
}

/// A night at the default threshold.
fn night<'a>(db: &'a Db, usage: &'a Path, open_prs: OpenPrs<'a>) -> Night<'a> {
    Night { db, usage, threshold: 70, open_prs }
}

fn is_eligible(db: &Db, id: &str, usage: &Path, open_prs: OpenPrs) -> bool {
    night(db, usage, open_prs).eligible(&read(db, id)).unwrap()
}

// The settings

#[test]
fn the_switch_is_off_until_saved_on() {
    let db = memory_db();
    let c = db.lock().unwrap();
    assert!(!enabled(&c).unwrap());
    for (saved, on) in [("true", true), ("false", false), ("yes", false)] {
        db::set_setting(&c, ENABLED, saved).unwrap();
        assert_eq!(enabled(&c).unwrap(), on, "{saved}");
    }
}

#[test]
fn the_threshold_is_70_unless_saved_as_0_to_100() {
    let db = memory_db();
    let c = db.lock().unwrap();
    assert_eq!(threshold(&c).unwrap(), 70);
    for (saved, read) in [("0", 0), ("100", 100), ("45", 45), ("101", 70), ("-1", 70), ("most", 70)] {
        db::set_setting(&c, THRESHOLD, saved).unwrap();
        assert_eq!(threshold(&c).unwrap(), read, "{saved}");
    }
}

#[test]
fn a_threshold_above_100_is_refused() {
    assert_eq!(refuse_bad_threshold(0), Ok(()));
    assert_eq!(refuse_bad_threshold(100), Ok(()));
    assert_eq!(refuse_bad_threshold(101).unwrap_err(), "The overnight usage threshold must be 0 to 100%.");
}

#[test]
fn the_settings_fail_when_the_database_cannot_be_read() {
    let c = Connection::open_in_memory().unwrap();
    assert!(enabled(&c).is_err());
    assert!(threshold(&c).is_err());
    assert!(claim_night(&c, "2026-12-15", 3).is_err());
}

// Once a night

#[test]
fn the_run_happens_once_a_day_in_the_3_am_hour_while_switched_on() {
    let db = memory_db();
    let c = db.lock().unwrap();
    assert!(!claim_night(&c, "2026-12-15", 3).unwrap(), "switched off");
    db::set_setting(&c, ENABLED, "true").unwrap();
    assert!(!claim_night(&c, "2026-12-15", 2).unwrap(), "before 3 am");
    assert!(claim_night(&c, "2026-12-15", 3).unwrap());
    assert_eq!(db::get_setting(&c, LAST_RUN).unwrap().as_deref(), Some("2026-12-15"));
    assert!(!claim_night(&c, "2026-12-15", 3).unwrap(), "again the same night");
    // Harness opened after the 3 am hour: nothing runs that day.
    assert!(!claim_night(&c, "2026-12-16", 4).unwrap());
    assert!(claim_night(&c, "2026-12-16", 3).unwrap());
}

#[test]
fn the_local_clock_gives_a_date_and_an_hour() {
    let (today, hour) = local_now().unwrap();
    assert_eq!(today.len(), 10);
    assert_eq!((&today[4..5], &today[7..8]), ("-", "-"));
    assert!((0..24).contains(&hour));
}

// Which projects are eligible

#[test]
fn a_fixed_account_at_or_over_the_threshold_is_skipped() {
    let db = memory_db();
    let id = project(&db, "p");
    set(&db, &db::account_key(&id), "work");
    assert!(!is_eligible(&db, &id, &weekly("work", 70.0), &no_prs));
    assert!(!is_eligible(&db, &id, &weekly("work", 95.0), &no_prs));
    assert!(is_eligible(&db, &id, &weekly("work", 69.9), &no_prs));
    // The main login's figure does not count for a project on another account.
    assert!(is_eligible(&db, &id, &weekly(accounts::MAIN, 99.0), &no_prs));
}

#[test]
fn an_account_with_no_weekly_figure_counts_as_under_the_threshold() {
    let db = memory_db();
    let id = project(&db, "p");
    assert!(is_eligible(&db, &id, &usage_with(&[], 1000), &no_prs));
    assert!(is_eligible(&db, &id, &usage_with(&[(accounts::MAIN, Some(99.0), None)], 1000), &no_prs), "only a five-hour figure");
    assert!(is_eligible(&db, &id, &usage_with(&[(accounts::MAIN, None, Some(99.0))], -1), &no_prs), "a window that has reset");
}

#[test]
fn an_automatic_project_uses_the_account_automatic_would_pick() {
    let db = memory_db();
    set(&db, "claude_accounts", r#"["spare"]"#);
    let id = project(&db, "p");
    set(&db, &db::automatic_key(&id), "1");
    // The main login is at its five-hour switch threshold, so Automatic picks the spare account.
    let usage = |main_weekly: f64, spare_weekly: f64| usage_with(&[(accounts::MAIN, Some(96.0), Some(main_weekly)), ("spare", None, Some(spare_weekly))], 1000);
    assert!(!is_eligible(&db, &id, &usage(10.0, 80.0), &no_prs));
    assert!(is_eligible(&db, &id, &usage(90.0, 10.0), &no_prs));
}

#[test]
fn a_project_with_queue_items_is_skipped() {
    let db = memory_db();
    let id = project(&db, "p");
    let item = db::add_proposed_queue_item(&db.lock().unwrap(), &id, "Fix it").unwrap();
    assert!(!is_eligible(&db, &id, &usage_with(&[], 1000), &no_prs));
    db::archive_queue_item(&db.lock().unwrap(), item, false).unwrap();
    assert!(is_eligible(&db, &id, &usage_with(&[], 1000), &no_prs), "an archived item does not count");
}

#[test]
fn a_project_with_an_open_pull_request_the_sidebar_lists_is_skipped() {
    let db = memory_db();
    let id = project(&db, "p");
    let usage = usage_with(&[], 1000);
    let with = |pr: Value| prs_from(HashMap::from([("/r/p", vec![pr])]));
    assert!(!is_eligible(&db, &id, &usage, &with(json!({"number": 1, "involved": true}))));
    assert!(!is_eligible(&db, &id, &usage, &with(json!({"number": 1}))), "no involved field");
    assert!(is_eligible(&db, &id, &usage, &with(json!({"number": 1, "involved": false}))), "someone else's");
    // Dependabot's count while the project shows them, unless the folder's own choice hides them.
    let dependabot = with(json!({"number": 2, "involved": false, "dependabot": true}));
    assert!(!is_eligible(&db, &id, &usage, &dependabot));
    set(&db, &db::dependabot_prs_key(&id), "0");
    assert!(is_eligible(&db, &id, &usage, &dependabot));
    set(&db, &db::dependabot_overrides_key(&id), r#"{"/r/p": true}"#);
    assert!(!is_eligible(&db, &id, &usage, &dependabot));
}

#[test]
fn a_check_that_fails_fails_eligible() {
    let db = memory_db();
    let id = project(&db, "broken");
    let prs = prs_from(HashMap::new());
    assert_eq!(night(&db, &usage_with(&[], 1000), &prs).eligible(&read(&db, &id)).unwrap_err(), "GitHub did not answer.");
    let id = project(&db, "p");
    set(&db, &db::automatic_key(&id), "1");
    let p = read(&db, &id);
    set(&db, "claude_accounts", "not json");
    assert!(night(&db, &usage_with(&[], 1000), &no_prs).eligible(&p).is_err());
}

#[test]
fn every_project_is_above_the_agent_line_until_there_is_one() {
    let db = memory_db();
    let id = project(&db, "p");
    assert!(above_agent_line(&read(&db, &id)));
}

// The night's run

/// The live items of project `id`: (text, fixed model, waits for the user).
fn items(db: &Db, id: &str) -> Vec<(String, Option<String>, bool)> {
    db::queue_items(&db.lock().unwrap(), id).unwrap().into_iter().map(|i| (i.text, i.fixed_model, i.no_automerge)).collect()
}

#[test]
fn a_skipped_project_does_not_stop_the_others() {
    let db = memory_db();
    let busy = project(&db, "busy");
    let broken = project(&db, "broken");
    let idle = project(&db, "idle");
    let over = project(&db, "over");
    set(&db, &db::account_key(&over), "work");
    let prs = prs_from(HashMap::from([("/r/busy", vec![json!({"number": 1})])]));
    let added = run(&db, &weekly("work", 80.0), &prs);
    assert_eq!(added.len(), 1);
    assert_eq!(items(&db, &idle), vec![(DEKLONK.to_string(), None, true)]);
    for id in [busy, broken, over] {
        assert!(items(&db, &id).is_empty());
    }
}

#[test]
fn a_production_project_also_gets_a_security_review_on_fable() {
    let db = memory_db();
    let id = project(&db, "p");
    set(&db, &db::production_key(&id), "1");
    let added = run(&db, &usage_with(&[], 1000), &no_prs);
    assert_eq!(added.len(), 2);
    assert_eq!(items(&db, &id), vec![(DEKLONK.to_string(), None, true), (SECURITY.to_string(), Some("fable".to_string()), true)]);
    // Its queue is no longer empty, so the next run adds nothing.
    assert!(run(&db, &usage_with(&[], 1000), &no_prs).is_empty());
}

#[test]
fn a_run_adds_nothing_when_the_database_cannot_be_read() {
    let db: Db = Mutex::new(Connection::open_in_memory().unwrap());
    assert!(run(&db, &usage_with(&[], 1000), &no_prs).is_empty());
}

#[test]
fn a_project_whose_items_cannot_be_added_adds_none() {
    let db = memory_db();
    let id = project(&db, "p");
    let p = read(&db, &id);
    db.lock().unwrap().execute_batch("DROP TABLE queue_events").unwrap();
    assert!(night(&db, &usage_with(&[], 1000), &no_prs).improve(&p).is_err());
}

#[test]
fn the_tickets_ask_for_one_deklonk_pull_request_and_a_review_that_stops_when_not_live() {
    assert!(DEKLONK.contains("/harness:deklonk"));
    assert!(DEKLONK.contains("CRAP"));
    assert!(DEKLONK.contains("Open one pull request"));
    assert!(SECURITY.contains("whether the project is live"));
    assert!(SECURITY.contains("harness-command queue cleanup"));
    assert!(SECURITY.contains("Open no pull request"));
}
