use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

mod sidebar_state;
mod read;
mod save;
mod save_rules;
mod checks;
mod project_account;
mod theme;
mod memory_warning;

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

// save_settings

/// What the Settings dialog sends, starting from values that save.
#[derive(Clone)]
struct Form {
    rules: String,
    rules_before_edit: String,
    folders_location: String,
    notify_mac: bool,
    auto_update: bool,
    keep_awake: bool,
    chimes: bool,
    show_shortcuts: bool,
    show_system_project: bool,
    overnight_enabled: bool,
    overnight_threshold: u8,
    sharing: bool,
    agents_at_once: usize,
    working_trees_total: usize,
    personas: Vec<personas::Persona>,
    newer_pending: Vec<String>,
    plugin_allowed: BTreeMap<String, Vec<String>>,
}

impl Form {
    fn new() -> Form {
        Form {
            rules: "Keep it short.".into(),
            rules_before_edit: String::new(),
            folders_location: "~/code".into(),
            notify_mac: false,
            auto_update: true,
            keep_awake: true,
            chimes: true,
            show_shortcuts: false,
            show_system_project: true,
            overnight_enabled: true,
            overnight_threshold: 65,
            sharing: true,
            agents_at_once: 3,
            working_trees_total: 10,
            personas: personas::defaults(),
            newer_pending: vec![],
            plugin_allowed: BTreeMap::from([("writer".to_string(), vec!["p@market".to_string()]), ("empty".to_string(), vec![])]),
        }
    }

    fn save_to(self, data: Result<PathBuf, String>, home: Result<PathBuf, String>, db: &Db) -> Result<(), String> {
        let settings = SettingsToSave {
            rules: self.rules,
            rules_before_edit: self.rules_before_edit,
            folders_location: self.folders_location,
            notify_mac: self.notify_mac,
            auto_update: self.auto_update,
            keep_awake: self.keep_awake,
            chimes: self.chimes,
            show_shortcuts: self.show_shortcuts,
            show_system_project: self.show_system_project,
            overnight_enabled: self.overnight_enabled,
            overnight_threshold: self.overnight_threshold,
            sharing: self.sharing,
            agents_at_once: self.agents_at_once,
            working_trees_total: self.working_trees_total,
            personas: self.personas,
            newer_pending: self.newer_pending,
            plugin_allowed: self.plugin_allowed,
        };
        save_settings_in(data, home, db, settings, |on| AWAKE_APPLIED.set(Some(on)))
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
