import { type Persona } from "../util";

export type Settings = {
  rules: string;
  folders_location: string;
  notify_mac: boolean;
  auto_update: boolean;
  // Keep the Mac from sleeping when idle while Harness runs, so the phone can reach it.
  keep_awake: boolean;
  // Play a chime when something new needs the user (app/useChimes.ts). On unless switched off here.
  chimes: boolean;
  // Show the keyboard shortcuts on the New chat and New item buttons. On unless switched off here.
  show_shortcuts: boolean;
  // List the hidden System project, where every helper agent runs, with the other projects. Off unless switched on.
  show_system_project: boolean;
  // At 4 am, give each idle project improvement work (overnight.rs), unless its Claude account has used this percent
  // of its weekly limit.
  overnight_enabled: boolean;
  overnight_threshold: number;
  // Whether the people invited to a chat can read Harness and chat (remote.rs). On unless switched off here.
  sharing: boolean;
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
  // Saved by set_automatic, not save_settings.
  automatic: boolean;
  // Saved by set_trim_prompts, not save_settings.
  trim_prompts: boolean;
  // Saved by set_work_view, not save_settings.
  work_view: boolean;
  // The color theme, one of theme.ts THEMES. Saved by set_theme, not save_settings.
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
// The last merge of new default rules into the user's edited rules (rules/update.rs), until its rules are restored.
// kept_rules: the user's rules kept over the new default's, each with the default's version; null on either side is a
// rule that side removed. seen: whether the sidebar's notice was clicked.
export type RulesUpdate = {
  incoming_rules: string[];
  kept_rules: { yours: string | null; default: string | null }[];
  replaced_rules: string;
  seen: boolean;
};
