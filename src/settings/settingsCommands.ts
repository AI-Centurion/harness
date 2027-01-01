import { invoke } from "../transport";
import { clampTrees } from "./WorkingTrees";
import { type Plugins, type Settings } from "./types";

// How the settings are read from and sent to the back end (commands/settings).

export const load = () =>
  Promise.all([invoke<Omit<Settings, "plugins">>("get_settings"), invoke<Plugins>("get_plugins")]).then(([s, plugins]) => ({ ...s, plugins }));

export const saveArguments = (s: Settings) => ({
  rules: s.rules,
  foldersLocation: s.folders_location,
  notifyMac: s.notify_mac,
  autoUpdate: s.auto_update,
  keepAwake: s.keep_awake,
  chimes: s.chimes,
  showShortcuts: s.show_shortcuts,
  showSystemProject: s.show_system_project,
  overnightEnabled: s.overnight_enabled,
  overnightThreshold: s.overnight_threshold,
  sharing: s.sharing,
  agentsAtOnce: s.agents_at_once,
  workingTreesTotal: clampTrees(s.working_trees_total),
  personas: s.personas.personas,
  newerPending: Object.keys(s.personas.newer),
  // Only personas that still exist: a deleted one's choices go with it.
  pluginAllowed: Object.fromEntries(s.personas.personas.map((p) => [p.name, s.plugins.allowed[p.name] ?? []])),
});

export const savesTheSame = (a: Settings, b: Settings) => JSON.stringify(saveArguments(a)) === JSON.stringify(saveArguments(b));
