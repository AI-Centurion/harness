//! Reading the Settings panel's values from the settings table.

use super::*;

pub(crate) fn read_settings(c: &Connection) -> Result<Settings, String> {
    let (ram_gb, free_disk_gb) = read_cached_sizes(c)?;
    let (agents_at_once, working_trees_total) = read_pool_sizes(c)?;
    let (notify_mac, auto_update, automatic) = read_switches(c)?;
    let (rules, permission_mode) = read_agent_options(c)?;
    Ok(Settings {
        rules,
        folders_location: folders_location(c)?,
        notify_mac,
        auto_update,
        keep_awake: awake::enabled(c)?,
        chimes: read_bool_setting(c, CHIMES, true)?,
        show_system_project: read_bool_setting(c, SHOW_SYSTEM_PROJECT, false)?,
        overnight_enabled: overnight::enabled(c)?,
        overnight_threshold: overnight::threshold(c)?,
        sharing: remote::sharing_on(c)?,
        agents_at_once,
        working_trees_total,
        ram_gb,
        free_disk_gb,
        recommended_agents: ram_gb.map(queue::recommended_agents),
        recommended_trees: free_disk_gb.map(queue::recommended_trees),
        permission_mode,
        automatic,
        trim_prompts: harness_core::proxy::enabled(c)?,
        work_view: read_bool_setting(c, WORK_VIEW, false)?,
        theme: theme::read_theme(c)?,
        default_rules: tmux::DEFAULT_RULES,
        production_rules: tmux::PRODUCTION_RULES,
        personas: personas::load(c)?,
        default_personas: personas::defaults(),
    })
}

/// The installed memory and the free disk space in GB as last cached (`get_settings`); None for one never cached.
pub(super) fn read_cached_sizes(c: &Connection) -> Result<(Option<u64>, Option<u64>), String> {
    let cached = |key| Ok::<_, String>(db::get_setting(c, key)?.and_then(|v| v.parse::<u64>().ok()));
    Ok((cached(RAM_GB)?, cached(FREE_DISK_GB)?))
}

/// Agents in parallel, and the working trees queue workers and conversations share.
pub(super) fn read_pool_sizes(c: &Connection) -> Result<(usize, usize), String> {
    Ok((queue::agents_at_once(c)?, queue::pool_size(c)?))
}

/// The on and off settings: Mac notifications, automatic updates and Automatic.
pub(super) fn read_switches(c: &Connection) -> Result<(bool, bool, bool), String> {
    Ok((
        read_bool_setting(c, notify::MAC, true)?,
        read_bool_setting(c, update::AUTO, false)?,
        read_bool_setting(c, db::AUTOMATIC, true)?,
    ))
}

/// A setting saved as "true" or "false"; `default` when never saved or saved as anything else.
pub(super) fn read_bool_setting(c: &Connection, key: &str, default: bool) -> Result<bool, String> {
    Ok(match db::get_setting(c, key)?.as_deref() {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    })
}

/// What new agents start with: the rules and the permission mode.
pub(super) fn read_agent_options(c: &Connection) -> Result<(String, String), String> {
    Ok((
        db::get_setting(c, "rules")?.unwrap_or_else(|| tmux::DEFAULT_RULES.into()),
        // Never saved: empty, Claude Code's default.
        db::get_setting(c, PERMISSION_MODE)?.unwrap_or_default(),
    ))
}

/// Reads the installed memory and the free disk space again, caches them in the database, and returns the settings.
#[tauri::command(async)]
pub(crate) fn get_settings(app: AppHandle, db: State<Db>) -> Result<Settings, String> {
    let ram = queue::ram_gb().ok().filter(|&g| g > 0);
    let free = crate::git::free_space(&home(&app)?).map(|f| f / 1_000_000_000);
    with_db(&db, |c| {
        for (key, gb) in [(RAM_GB, ram), (FREE_DISK_GB, free)] {
            if let Some(gb) = gb {
                db::set_setting(c, key, &gb.to_string())?;
            }
        }
        read_settings(c)
    })
}
