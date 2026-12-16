use std::collections::HashMap;
use std::path::PathBuf;

use rusqlite::Connection;
use tauri::{AppHandle, Manager, State};

use crate::db::{self, instructions_key, state_key};
use crate::{Db, with_db, home};
pub(crate) use harness_core::identifier;
use crate::commands::projects::folders_location;
use crate::{accounts, awake, notify, overnight, personas, plugins, push, queue, remote, sessions, tmux, update, usage, workspace};

/// The personas as JSON for Claude Code's `--agents`, in the app's data folder; written at app start and on each
/// Settings save, and read by each queue worker's and conversation's start.
pub(crate) const AGENTS_FILE: &str = "agents.json";

pub(crate) fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map(|d| d.with_file_name(identifier())).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
pub(crate) struct Settings {
    pub(crate) rules: String,
    /// One of `tmux::MODELS`, or empty for Claude Code's default.
    pub(crate) model: String,
    relevant_prs_only: bool,
    folders_location: String,
    notify_mac: bool,
    auto_update: bool,
    /// Keep the Mac from sleeping when idle while Harness runs (awake.rs).
    keep_awake: bool,
    /// Whether the app plays a chime when something new needs the user (useChimes.ts).
    chimes: bool,
    /// Whether idle projects get improvement tickets at 3 am (overnight.rs), and the weekly usage in percent at or
    /// above which a project's account is too busy for them.
    overnight_enabled: bool,
    overnight_threshold: u8,
    /// Whether the people the owner invites on the tailnet can read Harness and chat (remote.rs `SHARING`).
    tailnet_sharing: bool,
    /// How many queue workers run at the same time (queue.rs).
    agents_at_once: usize,
    /// How many working trees the two pools keep together, and how many of them are the queue workers' (queue.rs
    /// `worker_pool_size`); the conversations' pool has the rest.
    working_trees_total: usize,
    worker_trees: usize,
    /// The installed memory and the free disk space in GB, as last read (`get_settings`), with what they recommend
    /// (queue.rs `recommended_agents`, `recommended_trees`). None until first read.
    ram_gb: Option<u64>,
    free_disk_gb: Option<u64>,
    recommended_agents: Option<usize>,
    recommended_trees: Option<usize>,
    /// The disk space each working tree's build cache takes (git.rs `cache_sizes`), measured by `get_settings` only;
    /// None when not measured.
    build_caches: Option<Vec<crate::git::CacheSize>>,
    /// The `--permission-mode` workers and conversations start with (one of PERMISSION_MODES), or empty for none.
    pub(crate) permission_mode: String,
    /// How new workers and conversations run: `terminal` (in tmux) or `json` (`claude -p`, agent.rs).
    pub(crate) agent_mode: String,
    /// The app-wide Automatic switch (`db::AUTOMATIC`), saved by `set_automatic`, not `save_settings`.
    automatic: bool,
    default_rules: &'static str,
    production_rules: &'static str,
    personas: personas::Store,
    default_personas: Vec<personas::Persona>,
}

/// The setting keys that cache the installed memory and the free disk space in GB (`get_settings`).
const RAM_GB: &str = "ram_gb";
const FREE_DISK_GB: &str = "free_disk_gb";

/// The setting key of the chime switch; on unless saved as "false".
const CHIMES: &str = "chimes";

/// The setting key of Settings' permission mode, and the modes `claude --permission-mode` accepts.
const PERMISSION_MODE: &str = "permission_mode";
const PERMISSION_MODES: &[&str] = &["acceptEdits", "auto", "bypassPermissions", "manual", "dontAsk", "plan"];
/// The setting key of how new agents run, and its values.
const AGENT_MODE: &str = "agent_mode";
const AGENT_MODES: &[&str] = &["terminal", "json"];

pub(crate) fn read_settings(c: &Connection) -> Result<Settings, String> {
    let (ram_gb, free_disk_gb) = read_cached_sizes(c)?;
    let (agents_at_once, working_trees_total, worker_trees) = read_pool_sizes(c)?;
    let (relevant_prs_only, notify_mac, auto_update, automatic) = read_switches(c)?;
    let (rules, model, permission_mode, agent_mode) = read_agent_options(c)?;
    Ok(Settings {
        rules,
        model,
        relevant_prs_only,
        folders_location: folders_location(c)?,
        notify_mac,
        auto_update,
        keep_awake: awake::enabled(c)?,
        chimes: read_bool_setting(c, CHIMES, true)?,
        overnight_enabled: overnight::enabled(c)?,
        overnight_threshold: overnight::threshold(c)?,
        tailnet_sharing: remote::sharing_on(c)?,
        agents_at_once,
        working_trees_total,
        worker_trees,
        ram_gb,
        free_disk_gb,
        recommended_agents: ram_gb.map(queue::recommended_agents),
        recommended_trees: free_disk_gb.map(queue::recommended_trees),
        build_caches: None,
        permission_mode,
        agent_mode,
        automatic,
        default_rules: tmux::DEFAULT_RULES,
        production_rules: tmux::PRODUCTION_RULES,
        personas: personas::load(c)?,
        default_personas: personas::defaults(),
    })
}

/// The installed memory and the free disk space in GB as last cached (`get_settings`); None for one never cached.
fn read_cached_sizes(c: &Connection) -> Result<(Option<u64>, Option<u64>), String> {
    let cached = |key| Ok::<_, String>(db::get_setting(c, key)?.and_then(|v| v.parse::<u64>().ok()));
    Ok((cached(RAM_GB)?, cached(FREE_DISK_GB)?))
}

/// Agents in parallel, the working trees in total, and the queue workers' share of them.
fn read_pool_sizes(c: &Connection) -> Result<(usize, usize, usize), String> {
    Ok((queue::agents_at_once(c)?, queue::working_trees_total(c)?, queue::worker_pool_size(c)?))
}

/// The on and off settings: relevant pull requests only, Mac notifications, automatic updates and Automatic.
fn read_switches(c: &Connection) -> Result<(bool, bool, bool, bool), String> {
    Ok((
        read_bool_setting(c, "relevant_prs_only", true)?,
        read_bool_setting(c, notify::MAC, true)?,
        read_bool_setting(c, update::AUTO, false)?,
        read_bool_setting(c, db::AUTOMATIC, true)?,
    ))
}

/// A setting saved as "true" or "false"; `default` when never saved or saved as anything else.
fn read_bool_setting(c: &Connection, key: &str, default: bool) -> Result<bool, String> {
    Ok(match db::get_setting(c, key)?.as_deref() {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    })
}

/// What new agents start with: the rules, the model, the permission mode and how they run.
fn read_agent_options(c: &Connection) -> Result<(String, String, String, String), String> {
    Ok((
        db::get_setting(c, "rules")?.unwrap_or_else(|| tmux::DEFAULT_RULES.into()),
        // Never saved: opus. Saved empty ("Claude Code's default"): no --model.
        db::get_setting(c, "model")?.unwrap_or_else(|| "opus".into()),
        // Never saved: empty, Claude Code's default.
        db::get_setting(c, PERMISSION_MODE)?.unwrap_or_default(),
        // Never saved: as JSON.
        db::get_setting(c, AGENT_MODE)?.filter(|m| AGENT_MODES.contains(&m.as_str())).unwrap_or_else(|| "json".into()),
    ))
}

/// Reads the installed memory and the free disk space again, caches them in the database, and returns the settings
/// with the build caches' sizes measured.
#[tauri::command(async)]
pub(crate) fn get_settings(app: AppHandle, db: State<Db>) -> Result<Settings, String> {
    let home = home(&app)?;
    let ram = queue::ram_gb().ok().filter(|&g| g > 0);
    let free = crate::git::free_space(&home).map(|f| f / 1_000_000_000);
    let settings = with_db(&db, |c| {
        for (key, gb) in [(RAM_GB, ram), (FREE_DISK_GB, free)] {
            if let Some(gb) = gb {
                db::set_setting(c, key, &gb.to_string())?;
            }
        }
        read_settings(c)
    })?;
    Ok(Settings { build_caches: Some(crate::git::cache_sizes(&home)), ..settings })
}

#[tauri::command(async)]
pub(crate) fn save_settings(
    app: AppHandle,
    db: State<Db>,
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
    plugin_allowed: std::collections::BTreeMap<String, Vec<String>>,
) -> Result<(), String> {
    save_settings_in(
        data_dir(&app),
        home(&app),
        &db,
        rules,
        model,
        relevant_prs_only,
        folders_location,
        notify_mac,
        auto_update,
        keep_awake,
        chimes,
        overnight_enabled,
        overnight_threshold,
        tailnet_sharing,
        agents_at_once,
        working_trees_total,
        worker_trees,
        permission_mode,
        agent_mode,
        personas,
        newer_pending,
        plugin_allowed,
        awake::apply,
    )?;
    remote::refresh(&app).map(|_| ())
}

/// `save_settings` with the app's data folder and home folder passed in, so tests can save into a temporary folder,
/// and `awake::apply` passed in as `apply_awake`, so tests start no `caffeinate`.
#[allow(clippy::too_many_arguments)]
fn save_settings_in(
    data_dir: Result<PathBuf, String>,
    home: Result<PathBuf, String>,
    db: &Db,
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
    // The newer defaults the user has not yet chosen for, by persona name.
    newer_pending: Vec<String>,
    // By persona name, the user's plugins its agents may load (plugins.rs).
    plugin_allowed: std::collections::BTreeMap<String, Vec<String>>,
    apply_awake: impl FnOnce(bool),
) -> Result<(), String> {
    refuse_unknown_model(&model)?;
    personas::validate(&personas, tmux::MODELS)?;
    refuse_bad_pool_sizes(agents_at_once, working_trees_total, worker_trees)?;
    refuse_unknown_modes(&permission_mode, &agent_mode)?;
    overnight::refuse_bad_threshold(overnight_threshold)?;
    write_agent_files(&data_dir?, &personas, &rules)?;
    let home = home?;
    let values = [
        ("rules", rules),
        ("model", model),
        ("relevant_prs_only", relevant_prs_only.to_string()),
        ("folders_location", folders_location),
        (notify::MAC, notify_mac.to_string()),
        (update::AUTO, auto_update.to_string()),
        (awake::KEY, keep_awake.to_string()),
        (CHIMES, chimes.to_string()),
        (overnight::ENABLED, overnight_enabled.to_string()),
        (overnight::THRESHOLD, overnight_threshold.to_string()),
        (remote::SHARING, tailnet_sharing.to_string()),
        (queue::AGENTS_AT_ONCE, agents_at_once.to_string()),
        (queue::WORKING_TREES_TOTAL, working_trees_total.to_string()),
        (queue::WORKER_TREES, worker_trees.to_string()),
        (PERMISSION_MODE, permission_mode),
        (AGENT_MODE, agent_mode),
    ];
    with_db(db, |c| store_in_database(c, &home, plugin_allowed, personas, &newer_pending, &values))?;
    apply_awake(keep_awake);
    queue::nudge();
    Ok(())
}

/// Refuses a model that is neither one of `tmux::MODELS` nor empty (Claude Code's default).
fn refuse_unknown_model(model: &str) -> Result<(), String> {
    if !model.is_empty() && !tmux::MODELS.contains(&model) {
        return Err(format!("Unknown model {model}."));
    }
    Ok(())
}

/// Refuses no agents in parallel, a working tree total outside `TREES_MIN` to `TREES_MAX`, and more worker trees than trees.
fn refuse_bad_pool_sizes(agents_at_once: usize, working_trees_total: usize, worker_trees: usize) -> Result<(), String> {
    if agents_at_once == 0 {
        return Err("Agents in parallel must be at least 1.".into());
    }
    if !(queue::TREES_MIN..=queue::TREES_MAX).contains(&working_trees_total) {
        return Err(format!("Working trees must be {} to {}.", queue::TREES_MIN, queue::TREES_MAX));
    }
    if worker_trees > working_trees_total {
        return Err(format!("At most {working_trees_total} working trees can go to queue workers."));
    }
    Ok(())
}

/// Refuses a permission mode outside PERMISSION_MODES (empty is none) and an agent mode outside AGENT_MODES.
fn refuse_unknown_modes(permission_mode: &str, agent_mode: &str) -> Result<(), String> {
    if !permission_mode.is_empty() && !PERMISSION_MODES.contains(&permission_mode) {
        return Err(format!("Unknown permission mode {permission_mode}."));
    }
    if !AGENT_MODES.contains(&agent_mode) {
        return Err(format!("Unknown agent mode {agent_mode}."));
    }
    Ok(())
}

/// Writes the personas file (AGENTS_FILE) and the rules file, which agents read when they start, into `data_dir`.
fn write_agent_files(data_dir: &std::path::Path, personas: &[personas::Persona], rules: &str) -> Result<(), String> {
    std::fs::write(data_dir.join(AGENTS_FILE), personas::agents_json(personas)).map_err(|e| format!("Could not save the personas file: {e}"))?;
    tmux::write_rules(data_dir, "rules.md", rules)?;
    Ok(())
}

/// Saves the plugins each persona may load, the personas, and each setting in `values`, in that order.
fn store_in_database(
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

/// The plugins for the Personas tab: the organization's, the user's, and which persona may load which.
#[tauri::command(async)]
pub(crate) fn get_plugins(app: AppHandle, db: State<Db>) -> Result<plugins::View, String> {
    let home = home(&app)?;
    with_db(&db, |c| plugins::view(c, &home))
}

/// The plugins an agent's start found that the user has not answered for yet.
#[tauri::command(async)]
pub(crate) fn pending_plugins(app: AppHandle, db: State<Db>) -> Result<Vec<String>, String> {
    let home = home(&app)?;
    with_db(&db, |c| plugins::pending(c, &home))
}

/// The user's answer for a new plugin: `allow` lets every persona's agents load it from now on.
#[tauri::command(async)]
pub(crate) fn decide_plugin(app: AppHandle, db: State<Db>, id: String, allow: bool) -> Result<(), String> {
    let home = home(&app)?;
    with_db(&db, |c| {
        let names: Vec<String> = personas::load(c)?.personas.into_iter().map(|p| p.name).collect();
        plugins::decide(c, &home, &id, allow, &names)
    })
}

#[derive(serde::Serialize)]
pub(crate) struct ProjectSettings {
    /// Empty when the project has none.
    instructions: String,
}

#[tauri::command(async)]
pub(crate) fn get_project_settings(db: State<Db>, id: String) -> Result<ProjectSettings, String> {
    let instructions = with_db(&db, |c| db::get_setting(c, &instructions_key(&id)))?.unwrap_or_default();
    Ok(ProjectSettings { instructions })
}

/// The saved JSON object of a project's state, `{}` when none.
fn read_project_state(c: &Connection, id: &str) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    Ok(db::get_setting(c, &state_key(id))?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

/// A project's last view and unsent text, read by each device when it opens the project.
#[tauri::command(async)]
pub(crate) fn get_project_state(db: State<Db>, id: String) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    with_db(&db, |c| read_project_state(c, &id))
}

/// Merges `state` into the saved object: each key given replaces the saved one, and null removes it,
/// so a device saving its view does not overwrite text typed on another.
#[tauri::command(async)]
pub(crate) fn save_project_state(db: State<Db>, id: String, state: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    // The id names a settings key, so only a real id may be saved.
    uuid::Uuid::parse_str(&id).map_err(|_| format!("No project with id {id}."))?;
    with_db(&db, |c| {
        let mut saved = read_project_state(c, &id)?;
        for (k, v) in state {
            if v.is_null() {
                saved.remove(&k);
            } else {
                saved.insert(k, v);
            }
        }
        db::set_setting(c, &state_key(&id), &serde_json::Value::Object(saved).to_string())
    })
}

/// The settings keys of the pull request page's pins: each a JSON list of the facts unpinned (hidden from the page,
/// still listed under Info), one for open pull requests and one for merged and closed ones. Unpinned ids are stored, so a
/// missing value pins everything and a fact added later starts pinned.
const PR_PINS_OPEN: &str = "pr_pins_open";
const PR_PINS_CLOSED: &str = "pr_pins_closed";

#[derive(serde::Serialize)]
pub(crate) struct PrPins {
    open_unpinned: Vec<String>,
    closed_unpinned: Vec<String>,
}

fn read_unpinned(c: &Connection, key: &str) -> Result<Vec<String>, String> {
    Ok(db::get_setting(c, key)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

fn read_pr_pins(c: &Connection) -> Result<PrPins, String> {
    Ok(PrPins { open_unpinned: read_unpinned(c, PR_PINS_OPEN)?, closed_unpinned: read_unpinned(c, PR_PINS_CLOSED)? })
}

#[tauri::command(async)]
pub(crate) fn get_pr_pins(db: State<Db>) -> Result<PrPins, String> {
    with_db(&db, read_pr_pins)
}

/// Pins or unpins one fact for open pull requests, or with `closed` for merged and closed ones; saved at once, apart
/// from the rest of Settings. Returns both lists as saved.
#[tauri::command(async)]
pub(crate) fn set_pr_pins(db: State<Db>, closed: bool, id: String, pinned: bool) -> Result<PrPins, String> {
    let key = if closed { PR_PINS_CLOSED } else { PR_PINS_OPEN };
    with_db(&db, |c| {
        let mut unpinned = read_unpinned(c, key)?;
        unpinned.retain(|u| *u != id);
        if !pinned {
            unpinned.push(id);
        }
        db::set_setting(c, key, &serde_json::to_string(&unpinned).map_err(|e| e.to_string())?)?;
        read_pr_pins(c)
    })
}

/// Phone access (see remote.rs), looked up again each time Settings asks.
#[tauri::command(async)]
pub(crate) fn remote_access(app: AppHandle) -> Result<remote::Status, String> {
    remote::refresh(&app)
}

/// Saved and applied at once, not with the rest of Settings. The first switch on makes the pairing token.
#[tauri::command(async)]
pub(crate) fn set_remote_access(app: AppHandle, db: State<Db>, on: bool) -> Result<remote::Status, String> {
    with_db(&db, |c| {
        if on && db::get_setting(c, remote::TOKEN)?.is_none() {
            db::set_setting(c, remote::TOKEN, &remote::new_token()?)?;
        }
        db::set_setting(c, remote::ON, &on.to_string())
    })?;
    remote::refresh(&app)
}

/// Replaces the pairing token, closes the terminals of devices paired with the old one and forgets their
/// notification subscriptions; their other requests are refused from now on, as each is checked against the saved token.
#[tauri::command(async)]
pub(crate) fn new_remote_token(app: AppHandle, db: State<Db>) -> Result<remote::Status, String> {
    // Phones paired with the old token stop getting notifications too.
    with_db(&db, |c| {
        db::set_setting(c, remote::TOKEN, &remote::new_token()?)?;
        db::clear_push_subscriptions(c)
    })?;
    app.state::<remote::Remote>().cut_off();
    remote::refresh(&app)
}

/// For the phone's Turn on notifications: the key to subscribe with, and whether the subscription with `endpoint`
/// (the phone's own, if it has one) is still saved here.
#[tauri::command(async)]
pub(crate) fn push_status(db: State<Db>, endpoint: Option<String>) -> Result<push::Status, String> {
    with_db(&db, |c| push::status(c, endpoint.as_deref()))
}

#[tauri::command(async)]
pub(crate) fn push_subscribe(db: State<Db>, endpoint: String, p256dh: String, auth: String, label: String, device: Option<String>) -> Result<(), String> {
    with_db(&db, |c| push::subscribe(c, &endpoint, &p256dh, &auth, &label, device.as_deref()))
}

#[tauri::command(async)]
pub(crate) fn push_unsubscribe(db: State<Db>, endpoint: String) -> Result<(), String> {
    with_db(&db, |c| db::remove_push_subscription(c, &endpoint))
}

/// The phones getting notifications, for the Pair phone dialog. Mac window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn push_phones(db: State<Db>) -> Result<Vec<db::PushPhone>, String> {
    with_db(&db, db::push_phones)
}

/// The Mac window had a mouse move, click or key press, so phones skip notifications for a minute (push::send).
/// Mac window only: labelled Mac in access.rs, so a phone cannot silence itself.
#[tauri::command(async)]
pub(crate) fn mac_in_use() {
    push::in_use();
}

/// Mac window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn remove_push_phone(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::remove_push_phone(c, id))
}

/// The running version. The page no longer calls it: `update_status` carries the version too, on the phone as well.
#[tauri::command(async)]
pub(crate) fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command(async)]
pub(crate) fn update_status(app: AppHandle) -> update::Report {
    update::report(&app)
}

/// A problem the sidebar's status orb shows. It goes to the phone too: never a token, address or host name.
#[derive(serde::Serialize)]
pub(crate) struct Warning {
    title: String,
    description: String,
    /// When it clears by itself (Unix seconds), which the page adds in local time.
    resets_at: Option<u64>,
}

/// Share of a usage limit at which an account in use is a warning.
const NEAR_LIMIT: f64 = 90.0;

/// The status orb's list; empty when all is well.
#[tauri::command(async)]
pub(crate) fn health(app: AppHandle) -> Result<Vec<Warning>, String> {
    let mut out = Vec::new();
    let warn = |title: String, description: String, resets_at| Warning { title, description, resets_at };
    if let Some(free) = crate::git::free_space(&home(&app)?).filter(|&f| f < crate::git::LOW_DISK) {
        out.push(warn(
            "The Mac's disk is nearly full".into(),
            format!(
                "{:.1} GB free on the Mac's disk. When it gets close to full, macOS quits apps to make room, the VPN app \
                 the phone connects through among them. Empty the Trash and delete large files you no longer need.",
                free as f64 / 1e9
            ),
            None,
        ));
    }
    if remote::phone_cut_off(&app) {
        out.push(warn(
            "The phone cannot connect".into(),
            "Phone access is switched on, but Harness is not listening for the phone. Open Pair phone to see why; \
             most often Tailscale is not running on the Mac."
                .into(),
            None,
        ));
    }
    // The accounts in use: those of the running tmux sessions, the main login for a session started without one.
    let mut in_use: Vec<String> = tmux::sessions().iter().map(|s| tmux::account(s).unwrap_or_else(|| accounts::MAIN.into())).collect();
    in_use.sort();
    in_use.dedup();
    let usage = usage_dir(&app)?;
    let now = usage::now();
    for account in in_use {
        let name = if account == accounts::MAIN { "Main login" } else { account.as_str() };
        if let Some(until) = usage::limited_until(&usage, &account, now, usage::HARD_LIMIT) {
            out.push(warn(
                format!("{name} has reached its Claude usage limit"),
                format!(
                    "Sessions on {name} get no answers from Claude until the limit resets. Queue workers and \
                     conversations of projects set to Automatic move to another account with usage left within a \
                     minute; for other sessions, choose another account in the project's settings."
                ),
                Some(until),
            ));
            continue;
        }
        for (used, resets, window) in usage::windows(&usage, &account) {
            if used >= NEAR_LIMIT && resets > now {
                out.push(warn(
                    format!("{name} has used {used:.0}% of its {window} Claude limit"),
                    format!("At 100%, sessions on {name} get no answers from Claude until the limit resets."),
                    Some(resets),
                ));
            }
        }
    }
    Ok(out)
}

/// One Claude account's limits for the sidebar footer: (percent used, reset time) for the five-hour window, then the
/// weekly one; None for a window not reported yet or already reset.
#[derive(serde::Serialize)]
pub(crate) struct AccountUsage {
    account: String,
    windows: [Option<(f64, u64)>; 2],
    /// The account Automatic starts new sessions on now.
    active: bool,
}

/// Every Claude account in Automatic's order, paused ones too, the main login first, with its last reported usage.
/// DeepSeek accounts have no Claude limits, so none is listed.
#[tauri::command(async)]
pub(crate) fn account_usage(app: AppHandle, db: State<Db>) -> Result<Vec<AccountUsage>, String> {
    let usage = usage_dir(&app)?;
    let now = usage::now();
    let (order, active) =
        with_db(&db, |c| Ok((accounts::claude_order(c)?, accounts::pick(c, Some(accounts::AUTO), &usage)?)))?;
    Ok(order
        .into_iter()
        .map(|account| {
            let w = usage::windows(&usage, &account);
            let pick = |name: &str| w.iter().find(|x| x.2 == name && x.1 > now).map(|x| (x.0, x.1));
            AccountUsage { windows: [pick("five-hour"), pick("weekly")], active: account == active, account }
        })
        .collect())
}

/// Every release's notes, and the version that ran when the dialog was last opened, for the About dialog; asked for
/// when it opens.
#[derive(serde::Serialize)]
pub(crate) struct ReleaseHistory {
    seen: Option<String>,
    notes: Vec<update::Notes>,
}

#[tauri::command]
pub(crate) async fn release_history(app: AppHandle, db: State<'_, Db>) -> Result<ReleaseHistory, String> {
    // Opening the dialog marks the running version seen, so the next open lists only what came after.
    let seen = with_db(&db, |c| {
        let seen = match update::seen_version(c)? {
            Some(seen) => Some(seen),
            // The first open since this was added: what came with the upgrade is still new.
            None => update::previous_version(c)?,
        };
        update::mark_seen(c, &app.package_info().version.to_string())?;
        Ok(seen)
    })?;
    let notes = tauri::async_runtime::spawn_blocking(update::history).await.map_err(|e| e.to_string())??;
    Ok(ReleaseHistory { seen, notes })
}

/// Downloads and installs the version the upgrade button names, then restarts; off the main thread while it downloads.
#[tauri::command]
pub(crate) async fn restart_to_update(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || update::install(&app)).await.map_err(|e| e.to_string())?
}

/// Quits and opens Harness again, from the About dialog; tmux sessions and the agents in them keep running, as on an update.
#[tauri::command(async)]
pub(crate) fn restart_app(app: AppHandle) -> Result<(), String> {
    update::restart(&app)
}

/// Empty instructions are saved as "", which means none.
#[tauri::command(async)]
pub(crate) fn save_project_settings(db: State<Db>, id: String, instructions: String) -> Result<(), String> {
    // The id names a settings key, so only a real id may be saved.
    uuid::Uuid::parse_str(&id).map_err(|_| format!("No project with id {id}."))?;
    with_db(&db, |c| db::set_setting(c, &instructions_key(&id), instructions.trim()))
}

/// Turns on or off whether the project counts Dependabot's pull requests among the ones that concern the user,
/// and saves the folders whose own choice overrides that.
#[tauri::command(async)]
pub(crate) fn set_project_dependabot_prs(db: State<Db>, id: String, on: bool, overrides: HashMap<String, bool>) -> Result<(), String> {
    // The id names a settings key, so only a real id may be saved.
    uuid::Uuid::parse_str(&id).map_err(|_| format!("No project with id {id}."))?;
    let overrides = serde_json::to_string(&overrides).map_err(|e| e.to_string())?;
    with_db(&db, |c| {
        db::set_setting(c, &db::dependabot_prs_key(&id), if on { "1" } else { "0" })?;
        db::set_setting(c, &db::dependabot_overrides_key(&id), &overrides)
    })
}

/// The saved accounts' names and kinds, oldest first; never their tokens or keys.
#[tauri::command(async)]
pub(crate) fn list_claude_accounts(db: State<Db>) -> Result<Vec<accounts::Saved>, String> {
    with_db(&db, accounts::saved)
}

/// Names of the saved Claude accounts that Automatic skips.
#[tauri::command(async)]
pub(crate) fn list_paused_claude_accounts(db: State<Db>) -> Result<Vec<String>, String> {
    with_db(&db, accounts::paused)
}

/// Pauses or resumes a saved account for Automatic. Sessions already running stay on it; new ones skip it.
/// Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn set_claude_account_paused(db: State<Db>, name: String, paused: bool) -> Result<(), String> {
    with_db(&db, |c| accounts::set_paused(c, &name, paused))
}

/// Every Claude account's switch threshold, the main login's included, by name: the percent of a usage window at which
/// Automatic moves a project on to the next account.
#[tauri::command(async)]
pub(crate) fn list_claude_account_thresholds(db: State<Db>) -> Result<HashMap<String, f64>, String> {
    with_db(&db, accounts::all_thresholds)
}

/// Sets a Claude account's switch threshold, kept to 1 to 100 percent. Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn set_claude_account_threshold(db: State<Db>, name: String, percent: f64) -> Result<(), String> {
    with_db(&db, |c| accounts::set_threshold(c, &name, percent))
}

/// Saves the token, or a DeepSeek account's API key, in the Keychain. Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn add_claude_account(db: State<Db>, name: String, kind: accounts::Kind, token: String) -> Result<(), String> {
    with_db(&db, |c| accounts::add(c, &name, kind, &token))
}

/// Desktop window only: labelled Mac in access.rs.
#[tauri::command(async)]
pub(crate) fn remove_claude_account(db: State<Db>, name: String) -> Result<(), String> {
    with_db(&db, |c| accounts::remove(c, &name))
}

/// Puts the project on Automatic (`account` is `accounts::AUTO`), or turns Automatic off for it and puts it on the main
/// login (`account` empty) or a saved account, saving both in one step (see `apply_account`).
#[tauri::command(async)]
pub(crate) fn set_project_account(app: AppHandle, db: State<Db>, id: String, account: String) -> Result<(), String> {
    set_project_account_in(&db, id, account, |project, save| apply_account(&app, project, save))
}

/// `set_project_account` with `apply_account` passed in as `apply`, so tests can run it without the app.
fn set_project_account_in(
    db: &Db,
    id: String,
    account: String,
    apply: impl FnOnce(&db::Project, &dyn Fn(&Connection) -> Result<(), String>) -> Result<(), String>,
) -> Result<(), String> {
    let auto = account == accounts::AUTO;
    if !auto {
        refuse_unsaved_account(db, &account)?;
    }
    let mut project = find_project(db, &id)?;
    project.automatic = auto;
    if !auto {
        project.account = Some(account.clone()).filter(|a| !a.is_empty());
    }
    apply(&project, &|c| save_account_choice(c, &id, &account, auto))
}

/// Refuses an account name that is not saved; empty, the main login, is always allowed.
fn refuse_unsaved_account(db: &Db, account: &str) -> Result<(), String> {
    if !account.is_empty() && !with_db(db, accounts::names)?.iter().any(|a| a == account) {
        return Err(format!("There is no saved account named {account}."));
    }
    Ok(())
}

/// The project with `id`, archived ones included.
fn find_project(db: &Db, id: &str) -> Result<db::Project, String> {
    let projects = with_db(db, |c| db::list_projects(c, true))?;
    projects.into_iter().find(|p| p.id == id).ok_or_else(|| format!("No project with id {id}."))
}

/// Saves the project's Automatic switch and, when it is off, its account (empty for the main login).
fn save_account_choice(c: &Connection, id: &str, account: &str, auto: bool) -> Result<(), String> {
    if !auto {
        db::set_setting(c, &db::account_key(id), account)?;
    }
    db::set_setting(c, &db::automatic_key(id), if auto { "1" } else { "0" })
}

/// Turns Automatic on or off for this project alone, over the app-wide switch.
#[tauri::command(async)]
pub(crate) fn set_project_automatic(app: AppHandle, db: State<Db>, id: String, on: bool) -> Result<(), String> {
    let projects = with_db(&db, |c| db::list_projects(c, true))?;
    let mut project = projects.into_iter().find(|p| p.id == id).ok_or_else(|| format!("No project with id {id}."))?;
    project.automatic = on;
    apply_account(&app, &project, |c| db::set_setting(c, &db::automatic_key(&id), if on { "1" } else { "0" }))
}

/// The app-wide Automatic switch, for every project without its own.
#[tauri::command(async)]
pub(crate) fn set_automatic(db: State<Db>, on: bool) -> Result<(), String> {
    with_db(&db, |c| db::set_setting(c, db::AUTOMATIC, &on.to_string()))
}

/// Saves with `save` the account settings `project` already holds, once the account that now applies has its token or
/// API key.
/// Workers and conversations take the account when they start; on Automatic, `queue::move_off_limits` moves them
/// when it reaches a usage limit.
fn apply_account(app: &AppHandle, project: &db::Project, save: impl FnOnce(&Connection) -> Result<(), String>) -> Result<(), String> {
    let db = app.state::<Db>();
    let usage = usage_dir(app)?;
    let now_on = with_db(&db, |c| accounts::pick(c, project.choice(), &usage))?;
    // Read before anything changes, so a missing token leaves the project as it was.
    accounts::login(&db, &now_on)?;
    with_db(&db, save)
}

/// Where usage.rs keeps each account's limits.
pub(crate) fn usage_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("usage"))
}

/// Every minute, each project's share of its account's usage limits, for `list_projects`; see `usage::shares`.
pub(crate) fn watch_usage(app: AppHandle) {
    std::thread::spawn(move || {
        let mut scans = std::collections::HashMap::new();
        loop {
            let _ = measure_usage(&app, &mut scans);
            if let Err(e) = queue::move_off_limits(&app) {
                eprintln!("usage: {e}");
            }
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });
}

fn measure_usage(app: &AppHandle, scans: &mut std::collections::HashMap<PathBuf, usage::Scan>) -> Result<(), String> {
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, false))?;
    let home = home(app)?;
    let claude = home.join(".claude");
    let list: Vec<_> = projects
        .iter()
        .map(|p| {
            // The account it is set to, Automatic as the main login.
            let account = p.choice().filter(|a| *a != accounts::AUTO).map(String::from);
            let own = workspace::root(&home).join(&p.id).to_string_lossy().into_owned();
            // The project's first folder and its own one.
            // shortcut: all of a folder's conversations count, those started outside Harness and other projects' in a shared first folder included; add the workers' working trees if the bars read low.
            let first = p.project_contexts.first().map(|f| f.path.clone());
            // Triagers run in the first folder's triage copy (queue.rs `triage_folder`).
            let copy = first.as_ref().map(|f| crate::git::triage_copy(&home, std::path::Path::new(f)).to_string_lossy().into_owned());
            let folders = first.into_iter().chain(copy).chain([own]).map(|f| sessions::records_dir(&claude, &f)).collect();
            (p.id.clone(), account.unwrap_or_else(|| accounts::MAIN.into()), folders)
        })
        .collect();
    let shares = usage::shares(&usage_dir(app)?, scans, &list);
    *usage::SHARES.lock().map_err(|e| e.to_string())? = shares;
    Ok(())
}

/// Names of the session panel's collapsed groups, shared by the Mac's window and the phone; None when never saved.
#[tauri::command(async)]
pub(crate) fn get_collapsed_groups(db: State<Db>) -> Result<Option<Vec<String>>, String> {
    let saved = with_db(&db, |c| db::get_setting(c, "collapsed_groups"))?;
    saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()
}

/// Stored as a JSON array of strings under `collapsed_groups`.
#[tauri::command(async)]
pub(crate) fn save_collapsed_groups(db: State<Db>, groups: Vec<String>) -> Result<(), String> {
    check_collapsed_groups(&groups)?;
    let value = serde_json::to_string(&groups).map_err(|e| e.to_string())?;
    with_db(&db, |c| db::set_setting(c, "collapsed_groups", &value))
}

/// No count limit: each project adds up to 9 entries (see seedCollapsed in App.tsx), and a cap made saves fail.
fn check_collapsed_groups(groups: &[String]) -> Result<(), String> {
    if groups.iter().any(|g| g.is_empty() || g.len() > 100) {
        return Err("Each group name must be 1 to 100 bytes.".into());
    }
    Ok(())
}

/// What the user last saw of each thing that can turn blue (`unreadKey` → rank, see `seen` in App.tsx), shared by
/// the Mac's window and the phone; None when never saved.
#[tauri::command(async)]
pub(crate) fn get_seen(db: State<Db>) -> Result<Option<std::collections::BTreeMap<String, i8>>, String> {
    let saved = with_db(&db, |c| db::get_setting(c, "seen"))?;
    saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()
}

/// Merges the changed entries into the map stored under `seen`, under the database lock, so two devices saving at
/// once each keep the other's entries.
#[tauri::command(async)]
pub(crate) fn save_seen(db: State<Db>, changed: std::collections::BTreeMap<String, i8>) -> Result<(), String> {
    check_seen(&changed)?;
    with_db(&db, |c| {
        let mut seen: std::collections::BTreeMap<String, i8> = match db::get_setting(c, "seen")? {
            Some(v) => serde_json::from_str(&v).map_err(|e| e.to_string())?,
            None => Default::default(),
        };
        seen.extend(changed);
        db::set_setting(c, "seen", &serde_json::to_string(&seen).map_err(|e| e.to_string())?)
    })
}

/// A key holds a session id, a tmux session or an agent name; ranks run 0 to 3 (itemRank in queue.tsx), and -1 marks
/// a key whose rank fell before it was opened (UNOPENED in useWaiting.ts).
fn check_seen(changed: &std::collections::BTreeMap<String, i8>) -> Result<(), String> {
    if changed.iter().any(|(k, &r)| k.is_empty() || k.len() > 1000 || !(-1..=3).contains(&r)) {
        return Err("Each seen key must be 1 to 1000 bytes, and each rank -1 to 3.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
