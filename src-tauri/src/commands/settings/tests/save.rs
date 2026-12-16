//! Saving every setting, and the files a save writes.

use super::*;

#[test]
fn save_settings_saves_every_setting() {
    let db = Mutex::new(memory_db());
    let form = Form::new();
    let (result, dir) = form.clone().save(&db);
    assert_eq!(result, Ok(()));
    assert_eq!(awake_applied(), Some(true));
    assert_eq!(std::fs::read_to_string(dir.join(AGENTS_FILE)).unwrap(), personas::agents_json(&form.personas));
    assert_eq!(std::fs::read_to_string(dir.join("rules.md")).unwrap(), "Keep it short.");
    let c = db.lock().unwrap();
    for (key, value) in [
        ("rules", "Keep it short."),
        ("model", "sonnet"),
        ("relevant_prs_only", "false"),
        ("folders_location", "~/code"),
        (notify::MAC, "false"),
        (update::AUTO, "true"),
        (awake::KEY, "true"),
        (CHIMES, "true"),
        (overnight::ENABLED, "true"),
        (overnight::THRESHOLD, "65"),
        (queue::AGENTS_AT_ONCE, "3"),
        (queue::WORKING_TREES_TOTAL, "10"),
        (queue::WORKER_TREES, "6"),
        (PERMISSION_MODE, "auto"),
        (AGENT_MODE, "terminal"),
    ] {
        assert_eq!(setting(&c, key).as_deref(), Some(value), "{key}");
    }
    assert_eq!(personas::load(&c).unwrap().personas, form.personas);
    let allowed = plugins::load(&c, &temp_dir("home")).unwrap().allowed;
    assert_eq!(allowed, BTreeMap::from([("writer".to_string(), vec!["p@market".to_string()])]));
}

#[test]
fn save_settings_saves_the_other_choices() {
    let db = Mutex::new(memory_db());
    let form = Form {
        rules: " ".into(),
        model: "".into(),
        relevant_prs_only: true,
        notify_mac: true,
        auto_update: false,
        keep_awake: false,
        chimes: false,
        overnight_enabled: false,
        overnight_threshold: 0,
        tailnet_sharing: false,
        agents_at_once: 1,
        working_trees_total: queue::TREES_MIN,
        worker_trees: queue::TREES_MIN,
        permission_mode: "".into(),
        agent_mode: "json".into(),
        ..Form::new()
    };
    let (result, dir) = form.save(&db);
    assert_eq!(result, Ok(()));
    assert_eq!(awake_applied(), Some(false));
    // Blank rules write no rules file.
    assert!(!dir.join("rules.md").exists());
    let c = db.lock().unwrap();
    for (key, value) in [
        ("rules", " "),
        ("model", ""),
        ("relevant_prs_only", "true"),
        (notify::MAC, "true"),
        (update::AUTO, "false"),
        (awake::KEY, "false"),
        (CHIMES, "false"),
        (overnight::ENABLED, "false"),
        (overnight::THRESHOLD, "0"),
        (remote::SHARING, "false"),
        (queue::AGENTS_AT_ONCE, "1"),
        (queue::WORKING_TREES_TOTAL, "4"),
        (queue::WORKER_TREES, "4"),
        (PERMISSION_MODE, ""),
        (AGENT_MODE, "json"),
    ] {
        assert_eq!(setting(&c, key).as_deref(), Some(value), "{key}");
    }
}

#[test]
fn save_settings_takes_the_largest_tree_count() {
    let db = Mutex::new(memory_db());
    let (result, _) = Form { working_trees_total: queue::TREES_MAX, worker_trees: 0, ..Form::new() }.save(&db);
    assert_eq!(result, Ok(()));
    assert_eq!(setting(&db.lock().unwrap(), queue::WORKING_TREES_TOTAL).as_deref(), Some("16"));
}
