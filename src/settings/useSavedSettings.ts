import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { setChimesOn } from "../app/useChimes";
import { load, saveArguments, savesTheSame } from "./settingsCommands";
import { type Settings } from "./types";

// Changes some settings. `save` stores the change at once, for a click; it resolves to whether that worked, and when
// it did not, the change is undone. `saveWhenIdle` waits for a pause in the changes, for typing and dragging.
export type SaveSettings = (change: Partial<Settings>) => Promise<boolean>;
export type SaveSettingsWhenIdle = (change: Partial<Settings>) => void;
// Shows a change the back end already stored (useSavedSettings `showStored`).
export type ShowStoredSettings = (change: Partial<Settings>) => void;

const IDLE_MS = 600;

// `settings` without `change`, where nothing newer has replaced it: those fields go back to their `stored` values.
function undo(settings: Settings, change: Partial<Settings>, stored: Settings): Settings {
  const undone = (Object.keys(change) as (keyof Settings)[]).filter((key) => settings[key] === change[key]);
  return { ...settings, ...Object.fromEntries(undone.map((key) => [key, stored[key]])) };
}

// `settings` with `change` applied, or null while the settings load.
const withChange = (settings: Settings | null, change: Partial<Settings>) => (settings ? { ...settings, ...change } : null);

// The settings, null while they load, saved as they change. `onSaved` gets the values once they are stored, so the app
// applies them without a restart.
export function useSavedSettings(onSaved: (s: Settings) => void) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);
  // What the controls show, readable by a save that started before the last render.
  const shown = useRef<Settings | null>(null);
  const stored = useRef<Settings | null>(null);
  const idle = useRef<ReturnType<typeof setTimeout>>(undefined);
  // The last save asked for. Each waits for the one before, so an older one never lands on top of a newer one.
  const lastSave = useRef<Promise<boolean>>(Promise.resolve(true));

  const show = (s: Settings | null) => {
    shown.current = s;
    setSettings(s);
  };

  useEffect(() => {
    load().then(
      (s) => {
        stored.current = s;
        show(s);
      },
      (e) => setError(String(e)),
    );
  }, []);

  async function store(): Promise<boolean> {
    const sent = shown.current;
    if (!sent || !stored.current || savesTheSame(sent, stored.current)) return true;
    try {
      // The rules as last stored, so a save that did not edit them leaves alone rules changed since, as a rules
      // update at app start does (commands/settings/save.rs).
      await invoke("save_settings", { settings: { ...saveArguments(sent), rulesBeforeEdit: stored.current.rules } });
    } catch (e) {
      setError(String(e));
      return false;
    }
    stored.current = sent;
    setChimesOn(sent.chimes);
    onSaved(sent);
    return true;
  }

  function apply(change: Partial<Settings>) {
    clearTimeout(idle.current);
    setError(null);
    show(withChange(shown.current, change));
  }

  // Stores what the controls show, without waiting for a pause.
  function saveNow(): Promise<boolean> {
    clearTimeout(idle.current);
    return (lastSave.current = lastSave.current.then(store));
  }

  const save: SaveSettings = (change) => {
    apply(change);
    return (lastSave.current = lastSave.current.then(store).then((ok) => {
      if (!ok && shown.current && stored.current) show(undo(shown.current, change, stored.current));
      return ok;
    }));
  };

  const saveWhenIdle: SaveSettingsWhenIdle = (change) => {
    apply(change);
    idle.current = setTimeout(saveNow, IDLE_MS);
  };

  // Shows `change` as already stored, for a value the back end changed itself, so no later save writes the old one back.
  const showStored: ShowStoredSettings = (change) => {
    stored.current = withChange(stored.current, change);
    show(withChange(shown.current, change));
  };

  return { settings, error, save, saveWhenIdle, saveNow, showStored };
}
