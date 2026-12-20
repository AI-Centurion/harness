//! Saving the Settings panel, and writing the agent files it changes.

use super::*;

#[tauri::command(async)]
pub(crate) fn save_settings(
    app: AppHandle,
    db: State<Db>,
    rules: String,
    model: String,
    folders_location: String,
    notify_mac: bool,
    auto_update: bool,
    keep_awake: bool,
    chimes: bool,
    show_system_project: bool,
    overnight_enabled: bool,
    overnight_threshold: u8,
    sharing: bool,
    agents_at_once: usize,
    working_trees_total: usize,
    permission_mode: String,
    agent_mode: String,
    personas: Vec<personas::Persona>,
    newer_pending: Vec<String>,
    plugin_allowed: std::collections::BTreeMap<String, Vec<String>>,
) -> Result<(), String> {
    let was_sharing = with_db(&db, remote::sharing_on)?;
    save_settings_in(
        data_dir(&app),
        home(&app),
        &db,
        rules,
        model,
        folders_location,
        notify_mac,
        auto_update,
        keep_awake,
        chimes,
        show_system_project,
        overnight_enabled,
        overnight_threshold,
        sharing,
        agents_at_once,
        working_trees_total,
        permission_mode,
        agent_mode,
        personas,
        newer_pending,
        plugin_allowed,
        awake::apply,
    )?;
    if was_sharing != sharing {
        remote::switched(&app)?;
    }
    Ok(())
}

/// `save_settings` with the app's data folder and home folder passed in, so tests can save into a temporary folder,
/// and `awake::apply` passed in as `apply_awake`, so tests start no `caffeinate`.
#[allow(clippy::too_many_arguments)]
pub(super) fn save_settings_in(
    data_dir: Result<PathBuf, String>,
    home: Result<PathBuf, String>,
    db: &Db,
    rules: String,
    model: String,
    folders_location: String,
    notify_mac: bool,
    auto_update: bool,
    keep_awake: bool,
    chimes: bool,
    show_system_project: bool,
    overnight_enabled: bool,
    overnight_threshold: u8,
    sharing: bool,
    agents_at_once: usize,
    working_trees_total: usize,
    permission_mode: String,
    agent_mode: String,
    personas: Vec<personas::Persona>,
    // The newer defaults the user has not yet chosen for, by persona name.
    newer_pending: Vec<String>,
    // By persona name, the user's plugins its agents may load (plugins.rs).
    plugin_allowed: std::collections::BTreeMap<String, Vec<String>>,
    apply_awake: impl FnOnce(bool),
) -> Result<(), String> {
    refuse_unknown_model(&model)?;
    personas::validate(&personas, tmux::MODELS)?;
    refuse_bad_pool_sizes(agents_at_once, working_trees_total)?;
    refuse_unknown_modes(&permission_mode, &agent_mode)?;
    overnight::refuse_bad_threshold(overnight_threshold)?;
    write_agent_files(&data_dir?, &personas, &rules)?;
    let home = home?;
    let values = [
        ("rules", rules),
        ("model", model),
        ("folders_location", folders_location),
        (notify::MAC, notify_mac.to_string()),
        (update::AUTO, auto_update.to_string()),
        (awake::KEY, keep_awake.to_string()),
        (CHIMES, chimes.to_string()),
        (SHOW_SYSTEM_PROJECT, show_system_project.to_string()),
        (overnight::ENABLED, overnight_enabled.to_string()),
        (overnight::THRESHOLD, overnight_threshold.to_string()),
        (remote::SHARING, sharing.to_string()),
        (queue::AGENTS_AT_ONCE, agents_at_once.to_string()),
        (queue::WORKING_TREES_TOTAL, working_trees_total.to_string()),
        (PERMISSION_MODE, permission_mode),
        (AGENT_MODE, agent_mode),
    ];
    with_db(db, |c| store_in_database(c, &home, plugin_allowed, personas, &newer_pending, &values))?;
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
