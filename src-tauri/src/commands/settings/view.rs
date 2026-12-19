//! The Settings panel's values, and the settings table keys that hold them.

use super::*;

#[derive(serde::Serialize)]
pub(crate) struct Settings {
    pub(crate) rules: String,
    /// One of `tmux::MODELS`, or empty for Claude Code's default.
    pub(crate) model: String,
    pub(super) folders_location: String,
    pub(super) notify_mac: bool,
    pub(super) auto_update: bool,
    /// Keep the Mac from sleeping when idle while Harness runs (awake.rs).
    pub(super) keep_awake: bool,
    /// Whether the app plays a chime when something new needs the user (useChimes.ts).
    pub(super) chimes: bool,
    /// Whether the sidebar lists the hidden System project, where every helper agent runs (db::SYSTEM_PROJECT).
    pub(super) show_system_project: bool,
    /// Whether idle projects get improvement tickets at 3 am (overnight.rs), and the weekly usage in percent at or
    /// above which a project's account is too busy for them.
    pub(super) overnight_enabled: bool,
    pub(super) overnight_threshold: u8,
    /// Whether the people the owner invites on the tailnet can read Harness and chat (remote.rs `SHARING`).
    pub(super) tailnet_sharing: bool,
    /// How many queue workers run at the same time (queue.rs).
    pub(super) agents_at_once: usize,
    /// How many working trees queue workers and conversations share (queue.rs `pool_size`).
    pub(super) working_trees_total: usize,
    /// The installed memory and the free disk space in GB, as last read (`get_settings`), with what they recommend
    /// (queue.rs `recommended_agents`, `recommended_trees`). None until first read.
    pub(super) ram_gb: Option<u64>,
    pub(super) free_disk_gb: Option<u64>,
    pub(super) recommended_agents: Option<usize>,
    pub(super) recommended_trees: Option<usize>,
    /// The disk space each working tree's build cache takes (git.rs `cache_sizes`), measured by `get_settings` only;
    /// None when not measured.
    pub(super) build_caches: Option<Vec<crate::git::CacheSize>>,
    /// The `--permission-mode` workers and conversations start with (one of PERMISSION_MODES), or empty for none.
    pub(crate) permission_mode: String,
    /// How new workers and conversations run: `terminal` (in tmux) or `json` (`claude -p`, agent.rs).
    pub(crate) agent_mode: String,
    /// The app-wide Automatic switch (`db::AUTOMATIC`), saved by `set_automatic`, not `save_settings`.
    pub(super) automatic: bool,
    /// The Trim prompts switch (proxy.rs), saved by `set_trim_prompts`, not `save_settings`.
    pub(super) trim_prompts: bool,
    /// Whether the sidebar shows the Work group in place of Pull requests, Agents and Working trees, saved by
    /// `set_work_view`, not `save_settings`.
    pub(super) work_view: bool,
    /// The color theme, one of `THEMES`, saved by `set_theme`, not `save_settings`.
    pub(super) theme: String,
    pub(super) default_rules: &'static str,
    pub(super) production_rules: &'static str,
    pub(super) personas: personas::Store,
    pub(super) default_personas: Vec<personas::Persona>,
}

/// The setting keys that cache the installed memory and the free disk space in GB (`get_settings`).
pub(super) const RAM_GB: &str = "ram_gb";
pub(super) const FREE_DISK_GB: &str = "free_disk_gb";

/// The setting key of the chime switch; on unless saved as "false".
pub(super) const CHIMES: &str = "chimes";
/// The setting key of the Show system project switch; off unless saved as "true".
pub(super) const SHOW_SYSTEM_PROJECT: &str = "show_system_project";

/// The setting key of the Work group switch; off unless saved as "true".
pub(super) const WORK_VIEW: &str = "work_view";

/// The setting key of Settings' permission mode, and the modes `claude --permission-mode` accepts.
pub(super) const PERMISSION_MODE: &str = "permission_mode";
pub(super) const PERMISSION_MODES: &[&str] = &["acceptEdits", "auto", "bypassPermissions", "manual", "dontAsk", "plan"];
/// The setting key of how new agents run, and its values.
pub(super) const AGENT_MODE: &str = "agent_mode";
pub(super) const AGENT_MODES: &[&str] = &["terminal", "json"];
