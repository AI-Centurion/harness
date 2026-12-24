import { type Persona } from "../../util";
import { type Settings } from "../types";

// The newer defaults without the one for `name`. Either choice settles a newer default: it is dropped from newer, and
// the save records the choice.
export const dropNewerDefault = (newer: Record<string, Persona>, name: string) =>
  Object.fromEntries(Object.entries(newer).filter(([newerName]) => newerName !== name));

// The change that saves `draft` at place `at` in the persona list, or adds it at its end when `at` is -1.
export function savePersona(settings: Settings, at: number, draft: Persona): Partial<Settings> {
  const list = settings.personas.personas;
  const personas = at >= 0 ? list.map((q, j) => (j === at ? draft : q)) : [...list, draft];
  // A renamed persona keeps the plugins its agents may load.
  const was = at >= 0 ? list[at].name : null;
  const { [was ?? ""]: kept, ...rest } = settings.plugins.allowed;
  const allowed = was !== null && was !== draft.name && kept ? { ...rest, [draft.name]: kept } : settings.plugins.allowed;
  return { personas: { ...settings.personas, personas }, plugins: { ...settings.plugins, allowed } };
}

// `settings` without the persona at place `at`.
export const withoutPersona = ({ personas: store }: Settings, at: number): Partial<Settings> => ({
  personas: { ...store, personas: store.personas.filter((_, i) => i !== at) },
});
