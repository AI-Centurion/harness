//! Saving the Settings panel, and writing the agent files it changes.

use super::*;

#[tauri::command(async)]
#[allow(clippy::too_many_arguments, reason = "the page sends each field as an argument of its own")]
pub(crate) fn save_settings(
    app: AppHandle,
    db: State<Db>,
    rules: String,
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
    plugin_allowed: std::collections::BTreeMap<String, Vec<String>>,
) -> Result<(), String> {
    let was_sharing = with_db(&db, remote::sharing_on)?;
    let settings = SettingsToSave {
        rules,
        folders_location,
        notify_mac,
        auto_update,
        keep_awake,
        chimes,
        show_shortcuts,
        show_system_project,
        overnight_enabled,
        overnight_threshold,
        sharing,
        agents_at_once,
        working_trees_total,
        personas,
        newer_pending,
        plugin_allowed,
    };
    save_settings_in(data_dir(&app), home(&app), &db, settings, awake::apply)?;
    if was_sharing != sharing {
        remote::switched(&app)?;
    }
    Ok(())
}

/// What the Settings panel sends to `save_settings`.
pub(super) struct SettingsToSave {
    pub(super) rules: String,
    pub(super) folders_location: String,
    pub(super) notify_mac: bool,
    pub(super) auto_update: bool,
    pub(super) keep_awake: bool,
    pub(super) chimes: bool,
    pub(super) show_shortcuts: bool,
    pub(super) show_system_project: bool,
    pub(super) overnight_enabled: bool,
    pub(super) overnight_threshold: u8,
    pub(super) sharing: bool,
    pub(super) agents_at_once: usize,
    pub(super) working_trees_total: usize,
    pub(super) personas: Vec<personas::Persona>,
    /// The newer defaults the user has not yet chosen for, by persona name.
    pub(super) newer_pending: Vec<String>,
    /// By persona name, the user's plugins its agents may load (plugins.rs).
    pub(super) plugin_allowed: std::collections::BTreeMap<String, Vec<String>>,
}

/// `save_settings` with the app's data folder and home folder passed in, so tests can save into a temporary folder,
/// and `awake::apply` passed in as `apply_awake`, so tests start no `caffeinate`.
pub(super) fn save_settings_in(
    data_dir: Result<PathBuf, String>,
    home: Result<PathBuf, String>,
    db: &Db,
    settings: SettingsToSave,
    apply_awake: impl FnOnce(bool),
) -> Result<(), String> {
    personas::validate(&settings.personas, tmux::MODELS)?;
    refuse_bad_pool_sizes(settings.agents_at_once, settings.working_trees_total)?;
    overnight::refuse_bad_threshold(settings.overnight_threshold)?;
    write_agent_files(&data_dir?, &settings.personas, &settings.rules)?;
    let home = home?;
    let keep_awake = settings.keep_awake;
    let values = [
        ("rules", settings.rules),
        ("folders_location", settings.folders_location),
        (notify::MAC, settings.notify_mac.to_string()),
        (update::AUTO, settings.auto_update.to_string()),
        (awake::KEY, keep_awake.to_string()),
        (CHIMES, settings.chimes.to_string()),
        (SHOW_SHORTCUTS, settings.show_shortcuts.to_string()),
        (SHOW_SYSTEM_PROJECT, settings.show_system_project.to_string()),
        (overnight::ENABLED, settings.overnight_enabled.to_string()),
        (overnight::THRESHOLD, settings.overnight_threshold.to_string()),
        (remote::SHARING, settings.sharing.to_string()),
        (queue::AGENTS_AT_ONCE, settings.agents_at_once.to_string()),
        (queue::WORKING_TREES_TOTAL, settings.working_trees_total.to_string()),
    ];
    with_db(db, |c| store_in_database(c, &home, settings.plugin_allowed, settings.personas, &settings.newer_pending, &values))?;
    apply_awake(keep_awake);
    queue::nudge();
    Ok(())
}

/// Writes the personas file (AGENTS_FILE) and the rules file, which agents read when they start, into `data_dir`.
pub(super) fn write_agent_files(data_dir: &std::path::Path, personas: &[personas::Persona], rules: &str) -> Result<(), String> {
    std::fs::write(data_dir.join(AGENTS_FILE), personas::agents_json(personas)).map_err(|e| format!("Could not save the personas file: {e}"))?;
    tmux::write_rules(data_dir, "rules.md", rules)?;
    Ok(())
}

/// Saves the plugins each persona may load, the personas, and each setting in `values`, in that order.
pub(super) fn store_in_database(
    c: &Connection,
    home: &std::path::Path,
    plugin_allowed: std::collections::BTreeMap<String, Vec<String>>,
    personas: Vec<personas::Persona>,
    newer_pending: &[String],
    values: &[(&str, String)],
) -> Result<(), String> {
    plugins::set_allowed(c, home, plugin_allowed)?;
    personas::save(c, personas, newer_pending)?;
    for (key, value) in values {
        db::set_setting(c, key, value)?;
    }
    Ok(())
}
