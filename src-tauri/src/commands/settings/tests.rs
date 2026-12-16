use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[test]
fn collapsed_groups_have_no_count_limit() {
    // The panel stores `<project id>/` plus `<project id>/<group>` for each of its 8 groups, and "/".
    let groups = ["", "Workers", "Pull requests", "Agents", "Project context", "Important files", "Artifacts", "Branches", "Working trees"];
    let mut all = vec!["/".to_string()];
    for p in 0..200 {
        let id = format!("{p:08}-0000-0000-0000-000000000000");
        all.extend(groups.iter().map(|g| format!("{id}/{g}")));
    }
    assert_eq!(check_collapsed_groups(&all), Ok(()));
    assert!(all.len() > 1000);
    assert!(check_collapsed_groups(&["".to_string()]).is_err());
    assert!(check_collapsed_groups(&["x".repeat(101)]).is_err());
}

#[test]
fn seen_rejects_empty_keys_and_unknown_ranks() {
    let one = |k: &str, r: i8| std::collections::BTreeMap::from([(k.to_string(), r)]);
    assert_eq!(check_seen(&one("q\n1", 3)), Ok(()));
    assert_eq!(check_seen(&one("q\n1", -1)), Ok(()));
    assert!(check_seen(&one("", 1)).is_err());
    assert!(check_seen(&one("q\n1", 4)).is_err());
    assert!(check_seen(&one("q\n1", -2)).is_err());
}

fn memory_db() -> Connection {
    db::open(":memory:").unwrap()
}

fn set(c: &Connection, pairs: &[(&str, &str)]) {
    for (k, v) in pairs {
        db::set_setting(c, k, v).unwrap();
    }
}

fn setting(c: &Connection, key: &str) -> Option<String> {
    db::get_setting(c, key).unwrap()
}

/// A new empty folder under the system's temporary folder.
fn temp_dir(label: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("harness-settings-{label}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// read_settings

#[test]
fn read_settings_gives_the_defaults_when_nothing_is_saved() {
    let c = memory_db();
    // Saved so the test does not depend on the machine's memory.
    set(&c, &[(queue::AGENTS_AT_ONCE, "3")]);
    let s = read_settings(&c).unwrap();
    assert_eq!(s.rules, tmux::DEFAULT_RULES);
    assert_eq!(s.model, "opus");
    assert!(s.relevant_prs_only);
    assert_eq!(s.folders_location, "~/Documents");
    assert!(s.notify_mac);
    assert!(!s.auto_update);
    assert!(s.keep_awake);
    assert!(s.chimes);
    assert!(!s.overnight_enabled);
    assert_eq!(s.overnight_threshold, 70);
    assert!(s.tailnet_sharing);
    assert_eq!(s.agents_at_once, 3);
    assert_eq!(s.working_trees_total, 8);
    assert_eq!(s.worker_trees, 4);
    assert_eq!((s.ram_gb, s.free_disk_gb, s.recommended_agents, s.recommended_trees), (None, None, None, None));
    assert_eq!(s.build_caches, None, "measured by get_settings only");
    assert_eq!(s.permission_mode, "");
    assert_eq!(s.agent_mode, "json");
    assert!(s.automatic);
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
            ("model", ""),
            ("relevant_prs_only", "false"),
            ("folders_location", "~/code"),
            (notify::MAC, "false"),
            (update::AUTO, "true"),
            (awake::KEY, "false"),
            (CHIMES, "false"),
            (overnight::ENABLED, "true"),
            (overnight::THRESHOLD, "40"),
            (remote::SHARING, "false"),
            (queue::AGENTS_AT_ONCE, "5"),
            (queue::WORKING_TREES_TOTAL, "12"),
            (queue::WORKER_TREES, "7"),
            (RAM_GB, "17"),
            (FREE_DISK_GB, "101"),
            (PERMISSION_MODE, "plan"),
            (AGENT_MODE, "terminal"),
            (db::AUTOMATIC, "false"),
        ],
    );
    let saved: Vec<personas::Persona> = personas::defaults().into_iter().filter(|p| !p.role.is_empty()).collect();
    personas::save(&c, saved.clone(), &[]).unwrap();
    let s = read_settings(&c).unwrap();
    assert_eq!(s.rules, "Be brief.");
    assert_eq!(s.model, "");
    assert!(!s.relevant_prs_only);
    assert_eq!(s.folders_location, "~/code");
    assert!(!s.notify_mac);
    assert!(s.auto_update);
    assert!(!s.keep_awake);
    assert!(!s.chimes);
    assert!(s.overnight_enabled);
    assert_eq!(s.overnight_threshold, 40);
    assert!(!s.tailnet_sharing);
    assert_eq!(s.agents_at_once, 5);
    assert_eq!(s.working_trees_total, 12);
    assert_eq!(s.worker_trees, 7);
    assert_eq!((s.ram_gb, s.free_disk_gb), (Some(17), Some(101)));
    assert_eq!((s.recommended_agents, s.recommended_trees), (Some(4), Some(25)));
    assert_eq!(s.permission_mode, "plan");
    assert_eq!(s.agent_mode, "terminal");
    assert!(!s.automatic);
    assert_eq!(s.personas.personas, saved);
}

#[test]
fn read_settings_reads_on_and_off_values_other_than_false_and_true_as_the_default() {
    let c = memory_db();
    set(
        &c,
        &[
            ("relevant_prs_only", "true"),
            (notify::MAC, "no"),
            (update::AUTO, "yes"),
            (awake::KEY, "off"),
            (CHIMES, "off"),
            (db::AUTOMATIC, "0"),
            (queue::AGENTS_AT_ONCE, "1"),
        ],
    );
    let s = read_settings(&c).unwrap();
    assert!(s.relevant_prs_only);
    assert!(s.notify_mac);
    assert!(!s.auto_update);
    assert!(s.keep_awake);
    assert!(s.chimes);
    assert!(s.automatic);
}

#[test]
fn read_settings_drops_an_unknown_agent_mode_and_unreadable_sizes() {
    let c = memory_db();
    set(&c, &[(AGENT_MODE, "tmux"), (RAM_GB, "lots"), (FREE_DISK_GB, "-1"), (queue::AGENTS_AT_ONCE, "2")]);
    let s = read_settings(&c).unwrap();
    assert_eq!(s.agent_mode, "json");
    assert_eq!((s.ram_gb, s.free_disk_gb, s.recommended_agents, s.recommended_trees), (None, None, None, None));
}

#[test]
fn read_settings_fails_when_the_database_cannot_be_read() {
    let c = Connection::open_in_memory().unwrap();
    assert_eq!(read_settings(&c).err().unwrap(), "Database error: no such table: settings");
}

// save_settings

/// What the Settings dialog sends, starting from values that save.
#[derive(Clone)]
struct Form {
    rules: String,
    model: String,
    relevant_prs_only: bool,
    folders_location: String,
    notify_mac: bool,
    auto_update: bool,
    keep_awake: bool,
    chimes: bool,
    overnight_enabled: bool,
    overnight_threshold: u8,
    tailnet_sharing: bool,
    agents_at_once: usize,
    working_trees_total: usize,
    worker_trees: usize,
    permission_mode: String,
    agent_mode: String,
    personas: Vec<personas::Persona>,
    newer_pending: Vec<String>,
    plugin_allowed: BTreeMap<String, Vec<String>>,
}

impl Form {
    fn new() -> Form {
        Form {
            rules: "Keep it short.".into(),
            model: "sonnet".into(),
            relevant_prs_only: false,
            folders_location: "~/code".into(),
            notify_mac: false,
            auto_update: true,
            keep_awake: true,
            chimes: true,
            overnight_enabled: true,
            overnight_threshold: 65,
            tailnet_sharing: true,
            agents_at_once: 3,
            working_trees_total: 10,
            worker_trees: 6,
            permission_mode: "auto".into(),
            agent_mode: "terminal".into(),
            personas: personas::defaults(),
            newer_pending: vec![],
            plugin_allowed: BTreeMap::from([("writer".to_string(), vec!["p@market".to_string()]), ("empty".to_string(), vec![])]),
        }
    }

    fn save_to(self, data: Result<PathBuf, String>, home: Result<PathBuf, String>, db: &Db) -> Result<(), String> {
        save_settings_in(
            data,
            home,
            db,
            self.rules,
            self.model,
            self.relevant_prs_only,
            self.folders_location,
            self.notify_mac,
            self.auto_update,
            self.keep_awake,
            self.chimes,
            self.overnight_enabled,
            self.overnight_threshold,
            self.tailnet_sharing,
            self.agents_at_once,
            self.working_trees_total,
            self.worker_trees,
            self.permission_mode,
            self.agent_mode,
            self.personas,
            self.newer_pending,
            self.plugin_allowed,
            |on| AWAKE_APPLIED.set(Some(on)),
        )
    }

    /// Saves into a new data folder and a new home folder; returns the result and the data folder.
    fn save(self, db: &Db) -> (Result<(), String>, PathBuf) {
        let dir = temp_dir("data");
        (self.save_to(Ok(dir.clone()), Ok(temp_dir("home")), db), dir)
    }
}

thread_local! {
    /// What the last save on this test's thread passed to `apply_awake`, if it got that far.
    static AWAKE_APPLIED: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Takes what the last save passed to `apply_awake`.
fn awake_applied() -> Option<bool> {
    AWAKE_APPLIED.take()
}

/// Saves `form`, expecting `error` and nothing written.
fn refused(form: Form, error: &str) {
    let db = Mutex::new(memory_db());
    let (result, dir) = form.save(&db);
    assert_eq!(result.err().unwrap(), error);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    assert_eq!(setting(&db.lock().unwrap(), "rules"), None);
    assert_eq!(awake_applied(), None);
}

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

#[test]
fn save_settings_refuses_an_unknown_model() {
    refused(Form { model: "gpt".into(), ..Form::new() }, "Unknown model gpt.");
}

#[test]
fn save_settings_refuses_an_invalid_persona() {
    let mut personas = personas::defaults();
    personas[0].name = "Bad Name".into();
    refused(Form { personas, ..Form::new() }, "The persona name \"Bad Name\" may hold only lower-case letters, digits and hyphens.");
}

#[test]
fn save_settings_refuses_no_agents_in_parallel() {
    refused(Form { agents_at_once: 0, ..Form::new() }, "Agents in parallel must be at least 1.");
}

#[test]
fn save_settings_refuses_a_tree_count_out_of_range() {
    for total in [queue::TREES_MIN - 1, queue::TREES_MAX + 1] {
        refused(Form { working_trees_total: total, worker_trees: 0, ..Form::new() }, "Working trees must be 4 to 16.");
    }
}

#[test]
fn save_settings_refuses_more_worker_trees_than_trees() {
    refused(Form { working_trees_total: 10, worker_trees: 11, ..Form::new() }, "At most 10 working trees can go to queue workers.");
}

#[test]
fn save_settings_refuses_an_unknown_permission_mode() {
    refused(Form { permission_mode: "yolo".into(), ..Form::new() }, "Unknown permission mode yolo.");
}

#[test]
fn save_settings_refuses_an_overnight_threshold_above_100() {
    refused(Form { overnight_threshold: 101, ..Form::new() }, "The overnight usage threshold must be 0 to 100%.");
}

#[test]
fn save_settings_refuses_an_unknown_agent_mode() {
    refused(Form { agent_mode: "".into(), ..Form::new() }, "Unknown agent mode .");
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
    assert!(result.err().unwrap().starts_with("Could not save the personas file: No such file or directory"));
    assert_eq!(setting(&db.lock().unwrap(), "rules"), None);
    assert_eq!(awake_applied(), None);
}

#[test]
fn save_settings_fails_when_the_rules_file_cannot_be_written() {
    let db = Mutex::new(memory_db());
    let dir = temp_dir("data");
    std::fs::create_dir(dir.join("rules.md")).unwrap();
    let result = Form::new().save_to(Ok(dir), Ok(temp_dir("home")), &db);
    assert!(result.err().unwrap().starts_with("Could not save the rules file: "));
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
    assert_eq!(result.err().unwrap(), "Database error: no such table: settings");
    assert_eq!(awake_applied(), None);
}

// set_project_account

/// What `set_project_account_in` handed to `apply`: the project's account and Automatic switch.
type Applied = Option<(Option<String>, bool)>;

/// Runs `set_project_account_in` with an `apply` that records the project and runs the save on the database.
fn set_account(db: &Db, id: &str, account: &str) -> (Result<(), String>, Applied) {
    let mut applied = None;
    let result = set_project_account_in(db, id.into(), account.into(), |p, save| {
        applied = Some((p.account.clone(), p.automatic));
        with_db(db, save)
    });
    (result, applied)
}

/// A database with one project and the saved account `work`; returns it and the project's id.
fn with_project() -> (Db, String) {
    let c = memory_db();
    let id = db::create_project(&c, "P").unwrap().id;
    set(&c, &[("claude_accounts", r#"["work"]"#)]);
    (Mutex::new(c), id)
}

#[test]
fn set_project_account_puts_the_project_on_automatic() {
    let (db, id) = with_project();
    db::set_setting(&db.lock().unwrap(), &db::account_key(&id), "work").unwrap();
    let (result, applied) = set_account(&db, &id, accounts::AUTO);
    assert_eq!(result, Ok(()));
    // The saved account stays, for when Automatic is turned off.
    assert_eq!(applied, Some((Some("work".into()), true)));
    let c = db.lock().unwrap();
    assert_eq!(setting(&c, &db::automatic_key(&id)).as_deref(), Some("1"));
    assert_eq!(setting(&c, &db::account_key(&id)).as_deref(), Some("work"));
}

#[test]
fn set_project_account_puts_the_project_on_a_saved_account() {
    let (db, id) = with_project();
    let (result, applied) = set_account(&db, &id, "work");
    assert_eq!(result, Ok(()));
    assert_eq!(applied, Some((Some("work".into()), false)));
    let c = db.lock().unwrap();
    assert_eq!(setting(&c, &db::automatic_key(&id)).as_deref(), Some("0"));
    assert_eq!(setting(&c, &db::account_key(&id)).as_deref(), Some("work"));
}

#[test]
fn set_project_account_puts_the_project_on_the_main_login() {
    let (db, id) = with_project();
    db::set_setting(&db.lock().unwrap(), &db::account_key(&id), "work").unwrap();
    let (result, applied) = set_account(&db, &id, "");
    assert_eq!(result, Ok(()));
    assert_eq!(applied, Some((None, false)));
    let c = db.lock().unwrap();
    assert_eq!(setting(&c, &db::automatic_key(&id)).as_deref(), Some("0"));
    assert_eq!(setting(&c, &db::account_key(&id)).as_deref(), Some(""));
}

#[test]
fn set_project_account_finds_an_archived_project() {
    let (db, id) = with_project();
    db::archive_project(&db.lock().unwrap(), &id).unwrap();
    let (result, applied) = set_account(&db, &id, "work");
    assert_eq!(result, Ok(()));
    assert_eq!(applied, Some((Some("work".into()), false)));
}

#[test]
fn set_project_account_refuses_an_account_not_saved() {
    let (db, id) = with_project();
    let (result, applied) = set_account(&db, &id, "home");
    assert_eq!(result.err().unwrap(), "There is no saved account named home.");
    assert_eq!(applied, None);
    assert_eq!(setting(&db.lock().unwrap(), &db::automatic_key(&id)), None);
}

#[test]
fn set_project_account_refuses_an_unknown_project() {
    let (db, _) = with_project();
    let (result, applied) = set_account(&db, "nope", "work");
    assert_eq!(result.err().unwrap(), "No project with id nope.");
    assert_eq!(applied, None);
}

#[test]
fn set_project_account_leaves_the_project_as_it_was_when_apply_fails() {
    let (db, id) = with_project();
    let result = set_project_account_in(&db, id.clone(), "work".into(), |_, _| Err("no token".into()));
    assert_eq!(result.err().unwrap(), "no token");
    assert_eq!(setting(&db.lock().unwrap(), &db::automatic_key(&id)), None);
}

#[test]
fn set_project_account_fails_when_the_database_cannot_be_read() {
    let db = Mutex::new(Connection::open_in_memory().unwrap());
    assert_eq!(set_account(&db, "x", "work").0.err().unwrap(), "Database error: no such table: settings");
    assert_eq!(set_account(&db, "x", "").0.err().unwrap(), "Database error: no such table: projects");
}
