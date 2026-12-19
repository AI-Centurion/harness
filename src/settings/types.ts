import { type Persona } from "../util";

export type Settings = {
  rules: string;
  model: string;
  folders_location: string;
  notify_mac: boolean;
  auto_update: boolean;
  // Keep the Mac from sleeping when idle while Harness runs, so the phone can reach it.
  keep_awake: boolean;
  // Play a chime when something new needs the user (app/useChimes.ts). On unless switched off here.
  chimes: boolean;
  // List the hidden System project, where every helper agent runs, with the other projects. Off unless switched on.
  show_system_project: boolean;
  // At 3 am, give each idle project improvement work (overnight.rs), unless its Claude account has used this percent
  // of its weekly limit.
  overnight_enabled: boolean;
  overnight_threshold: number;
  // Whether the people invited on the tailnet can read Harness and chat (remote.rs). On unless switched off here.
  tailnet_sharing: boolean;
  // How many queue workers run at the same time, across all projects.
  agents_at_once: number;
  // How many working trees queue workers and conversations share (4 to 16).
  working_trees_total: number;
  // The installed memory and the free disk space in GB, read again each time Settings opens, and what they recommend:
  // one agent per 4 GB of memory, one working tree per 4 GB of free disk space. Null when they could not be read.
  ram_gb: number | null;
  free_disk_gb: number | null;
  recommended_agents: number | null;
  recommended_trees: number | null;
  // The size of each working tree's build cache (git/caches.rs), by tree name, workers' trees first; null before
  // get_settings measures them.
  build_caches: { slot: string; bytes: number }[] | null;
  // The --permission-mode workers and conversations start with; empty for Claude's default.
  permission_mode: string;
  // How new workers and conversations run: "terminal" (in tmux) or "json" (claude -p, without a terminal).
  agent_mode: string;
  // Saved at once by set_automatic, not with Save.
  automatic: boolean;
  // Saved at once by set_trim_prompts, not with Save.
  trim_prompts: boolean;
  // Saved at once by set_work_view, not with Save.
  work_view: boolean;
  // The color theme, one of theme.ts THEMES. Saved at once by set_theme, not with Save.
  theme: string;
  default_rules: string;
  production_rules: string;
  personas: PersonaStore;
  default_personas: Persona[];
  // From get_plugins, loaded with the rest; its `allowed` is saved with the rest.
  plugins: Plugins;
};
// Claude Code plugins (plugins.rs). org: turned on by the organization, for every agent. yours: the user's own, each
// off for an agent unless `allowed` lists it under the agent's persona name.
export type Plugins = { org: string[]; yours: string[]; allowed: Record<string, string[]> };
// The user's personas as saved. newer: defaults that changed in an update after the user edited their copy,
// by name, kept until the user chooses.
export type PersonaStore = { personas: Persona[]; newer: Record<string, Persona> };
// The modes `claude --permission-mode` accepts (main.rs PERMISSION_MODES).
export const PERMISSION_MODES = ["acceptEdits", "auto", "bypassPermissions", "manual", "dontAsk", "plan"];
