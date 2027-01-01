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
        ("folders_location", "~/code"),
        (notify::MAC, "false"),
        (update::AUTO, "true"),
        (awake::KEY, "true"),
        (CHIMES, "true"),
        (SHOW_SHORTCUTS, "false"),
        (SHOW_SYSTEM_PROJECT, "true"),
        (overnight::ENABLED, "true"),
        (overnight::THRESHOLD, "65"),
        (queue::AGENTS_AT_ONCE, "3"),
        (queue::WORKING_TREES_TOTAL, "10"),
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
        notify_mac: true,
        auto_update: false,
        keep_awake: false,
        chimes: false,
        show_shortcuts: true,
        show_system_project: false,
        overnight_enabled: false,
        overnight_threshold: 0,
        sharing: false,
        agents_at_once: 1,
        working_trees_total: queue::TREES_MIN,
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
        (notify::MAC, "true"),
        (update::AUTO, "false"),
        (awake::KEY, "false"),
        (CHIMES, "false"),
        (SHOW_SHORTCUTS, "true"),
        (SHOW_SYSTEM_PROJECT, "false"),
        (overnight::ENABLED, "false"),
        (overnight::THRESHOLD, "0"),
        (remote::SHARING, "false"),
        (queue::AGENTS_AT_ONCE, "1"),
        (queue::WORKING_TREES_TOTAL, "4"),
    ] {
        assert_eq!(setting(&c, key).as_deref(), Some(value), "{key}");
    }
}

#[test]
fn save_settings_takes_the_largest_tree_count() {
    let db = Mutex::new(memory_db());
    let (result, _) = Form { working_trees_total: queue::TREES_MAX, ..Form::new() }.save(&db);
    assert_eq!(result, Ok(()));
    assert_eq!(setting(&db.lock().unwrap(), queue::WORKING_TREES_TOTAL).as_deref(), Some("16"));
}

#[test]
fn the_settings_panel_sends_its_fields_in_camel_case() {
    let sent = serde_json::json!({
        "rules": "Be brief.",
        "rulesBeforeEdit": "Be short.",
        "foldersLocation": "~/code",
        "notifyMac": true,
        "autoUpdate": false,
        "keepAwake": true,
        "chimes": false,
        "showShortcuts": false,
        "showSystemProject": true,
        "overnightEnabled": true,
        "overnightThreshold": 40,
        "sharing": false,
        "agentsAtOnce": 2,
        "workingTreesTotal": 9,
        "personas": [],
        "newerPending": ["writer"],
        "pluginAllowed": { "writer": ["p@market"] },
    });
    let s: SettingsToSave = serde_json::from_value(sent).unwrap();
    assert_eq!((s.rules.as_str(), s.rules_before_edit.as_str(), s.folders_location.as_str()), ("Be brief.", "Be short.", "~/code"));
    assert_eq!(
        (s.notify_mac, s.auto_update, s.keep_awake, s.chimes, s.show_shortcuts, s.show_system_project, s.overnight_enabled, s.sharing),
        (true, false, true, false, false, true, true, false)
    );
    assert_eq!((s.overnight_threshold, s.agents_at_once, s.working_trees_total), (40, 2, 9));
    assert!(s.personas.is_empty());
    assert_eq!(s.newer_pending, ["writer"]);
    assert_eq!(s.plugin_allowed, BTreeMap::from([("writer".to_string(), vec!["p@market".to_string()])]));
}
