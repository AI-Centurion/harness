//! The saves the Settings panel refuses, and the saves that fail part way.

use super::*;

#[test]
fn save_settings_refuses_an_unknown_model() {
    refused(
        Form {
            model: "gpt".into(),
            ..Form::new()
        },
        "Unknown model gpt.",
    );
}

#[test]
fn save_settings_refuses_an_invalid_persona() {
    let mut personas = personas::defaults();
    personas[0].name = "Bad Name".into();
    refused(
        Form {
            personas,
            ..Form::new()
        },
        "The persona name \"Bad Name\" may hold only lower-case letters, digits and hyphens.",
    );
}

#[test]
fn save_settings_refuses_no_agents_in_parallel() {
    refused(
        Form {
            agents_at_once: 0,
            ..Form::new()
        },
        "Agents in parallel must be at least 1.",
    );
}

#[test]
fn save_settings_refuses_a_tree_count_out_of_range() {
    for total in [queue::TREES_MIN - 1, queue::TREES_MAX + 1] {
        refused(
            Form {
                working_trees_total: total,
                ..Form::new()
            },
            "Working trees must be 4 to 16.",
        );
    }
}

#[test]
fn save_settings_refuses_an_unknown_permission_mode() {
    refused(
        Form {
            permission_mode: "yolo".into(),
            ..Form::new()
        },
        "Unknown permission mode yolo.",
    );
}

#[test]
fn save_settings_refuses_an_overnight_threshold_above_100() {
    refused(
        Form {
            overnight_threshold: 101,
            ..Form::new()
        },
        "The overnight usage threshold must be 0 to 100%.",
    );
}

#[test]
fn save_settings_refuses_an_unknown_agent_mode() {
    refused(
        Form {
            agent_mode: "".into(),
            ..Form::new()
        },
        "Unknown agent mode .",
    );
}

#[test]
fn save_settings_fails_without_the_data_folder() {
    let db = Mutex::new(memory_db());
    let result = Form::new().save_to(Err("no data folder".into()), Ok(temp_dir("home")), &db);
    assert_eq!(result.err().unwrap(), "no data folder");
    assert_eq!(setting(&db.lock().unwrap(), "rules"), None);
    assert_eq!(awake_applied(), None);
}

#[test]
fn save_settings_fails_when_the_personas_file_cannot_be_written() {
    let db = Mutex::new(memory_db());
    let missing = temp_dir("data").join("missing");
    let result = Form::new().save_to(Ok(missing), Ok(temp_dir("home")), &db);
    assert!(result
        .err()
        .unwrap()
        .starts_with("Could not save the personas file: No such file or directory"));
    assert_eq!(setting(&db.lock().unwrap(), "rules"), None);
    assert_eq!(awake_applied(), None);
}

#[test]
fn save_settings_fails_when_the_rules_file_cannot_be_written() {
    let db = Mutex::new(memory_db());
    let dir = temp_dir("data");
    std::fs::create_dir(dir.join("rules.md")).unwrap();
    let result = Form::new().save_to(Ok(dir), Ok(temp_dir("home")), &db);
    assert!(result
        .err()
        .unwrap()
        .starts_with("Could not save the rules file: "));
    assert_eq!(setting(&db.lock().unwrap(), "rules"), None);
    assert_eq!(awake_applied(), None);
}

#[test]
fn save_settings_writes_the_files_but_saves_nothing_without_the_home_folder() {
    let db = Mutex::new(memory_db());
    let dir = temp_dir("data");
    let result = Form::new().save_to(Ok(dir.clone()), Err("no home folder".into()), &db);
    assert_eq!(result.err().unwrap(), "no home folder");
    assert!(dir.join(AGENTS_FILE).exists());
    assert_eq!(setting(&db.lock().unwrap(), "rules"), None);
    assert_eq!(awake_applied(), None);
}

#[test]
fn save_settings_fails_when_the_database_cannot_be_written() {
    let db = Mutex::new(Connection::open_in_memory().unwrap());
    let (result, _) = Form::new().save(&db);
    assert_eq!(
        result.err().unwrap(),
        "Database error: no such table: settings"
    );
    assert_eq!(awake_applied(), None);
}
