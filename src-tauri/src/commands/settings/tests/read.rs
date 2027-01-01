//! Reading the Settings panel's values.

use super::*;

#[test]
fn read_settings_gives_the_defaults_when_nothing_is_saved() {
    let c = memory_db();
    // Saved so the test does not depend on the machine's memory.
    set(&c, &[(queue::AGENTS_AT_ONCE, "3")]);
    let s = read_settings(&c).unwrap();
    assert_eq!(s.rules, tmux::DEFAULT_RULES);
    assert_eq!(s.folders_location, "~/Documents");
    assert!(s.notify_mac);
    assert!(!s.auto_update);
    assert!(s.keep_awake);
    assert!(s.chimes);
    assert!(s.show_shortcuts);
    assert!(!s.show_system_project);
    assert!(!s.overnight_enabled);
    assert_eq!(s.overnight_threshold, 70);
    assert!(s.sharing);
    assert_eq!(s.agents_at_once, 3);
    assert_eq!(s.working_trees_total, 8);
    assert_eq!((s.ram_gb, s.free_disk_gb, s.recommended_agents, s.recommended_trees), (None, None, None, None));
    assert!(s.automatic);
    assert!(s.trim_prompts);
    assert_eq!(s.default_rules, tmux::DEFAULT_RULES);
    assert_eq!(s.production_rules, tmux::PRODUCTION_RULES);
    assert_eq!(s.personas, personas::load(&c).unwrap());
    assert_eq!(s.default_personas, personas::defaults());
}

#[test]
fn read_settings_gives_the_saved_values() {
    let c = memory_db();
    set(
        &c,
        &[
            ("rules", "Be brief."),
            ("folders_location", "~/code"),
            (notify::MAC, "false"),
            (update::AUTO, "true"),
            (awake::KEY, "false"),
            (CHIMES, "false"),
            (SHOW_SHORTCUTS, "false"),
            (SHOW_SYSTEM_PROJECT, "true"),
            (overnight::ENABLED, "true"),
            (overnight::THRESHOLD, "40"),
            (remote::SHARING, "false"),
            (queue::AGENTS_AT_ONCE, "5"),
            (queue::WORKING_TREES_TOTAL, "12"),
            (RAM_GB, "17"),
            (FREE_DISK_GB, "101"),
            (db::AUTOMATIC, "false"),
            (harness_core::proxy::TRIM_PROMPTS, "false"),
        ],
    );
    let saved: Vec<personas::Persona> = personas::defaults().into_iter().filter(|p| !p.role.is_empty()).collect();
    personas::save(&c, saved.clone(), &[]).unwrap();
    let s = read_settings(&c).unwrap();
    assert_eq!(s.rules, "Be brief.");
    assert_eq!(s.folders_location, "~/code");
    assert!(!s.notify_mac);
    assert!(s.auto_update);
    assert!(!s.keep_awake);
    assert!(!s.chimes);
    assert!(!s.show_shortcuts);
    assert!(s.show_system_project);
    assert!(s.overnight_enabled);
    assert_eq!(s.overnight_threshold, 40);
    assert!(!s.sharing);
    assert_eq!(s.agents_at_once, 5);
    assert_eq!(s.working_trees_total, 12);
    assert_eq!((s.ram_gb, s.free_disk_gb), (Some(17), Some(101)));
    assert_eq!((s.recommended_agents, s.recommended_trees), (Some(4), Some(25)));
    assert!(!s.automatic);
    assert!(!s.trim_prompts);
    assert_eq!(s.personas.personas, saved);
}

#[test]
fn read_settings_reads_on_and_off_values_other_than_false_and_true_as_the_default() {
    let c = memory_db();
    set(
        &c,
        &[
            (notify::MAC, "no"),
            (update::AUTO, "yes"),
            (awake::KEY, "off"),
            (CHIMES, "off"),
            (db::AUTOMATIC, "0"),
            (queue::AGENTS_AT_ONCE, "1"),
        ],
    );
    let s = read_settings(&c).unwrap();
    assert!(s.notify_mac);
    assert!(!s.auto_update);
    assert!(s.keep_awake);
    assert!(s.chimes);
    assert!(s.automatic);
}

#[test]
fn read_settings_drops_unreadable_sizes() {
    let c = memory_db();
    set(&c, &[(RAM_GB, "lots"), (FREE_DISK_GB, "-1"), (queue::AGENTS_AT_ONCE, "2")]);
    let s = read_settings(&c).unwrap();
    assert_eq!((s.ram_gb, s.free_disk_gb, s.recommended_agents, s.recommended_trees), (None, None, None, None));
}

#[test]
fn read_settings_fails_when_the_database_cannot_be_read() {
    let c = Connection::open_in_memory().unwrap();
    assert_eq!(read_settings(&c).err().unwrap(), "Database error: no such table: settings");
}

#[test]
fn cache_sizes_saves_the_measured_sizes_and_keeps_a_cached_one_not_measured() {
    let c = memory_db();
    set(&c, &[(RAM_GB, "16"), (FREE_DISK_GB, "50")]);
    cache_sizes(&c, Some(32), None).unwrap();
    assert_eq!(read_cached_sizes(&c).unwrap(), (Some(32), Some(50)));
    cache_sizes(&c, None, Some(120)).unwrap();
    assert_eq!(read_cached_sizes(&c).unwrap(), (Some(32), Some(120)));
}
