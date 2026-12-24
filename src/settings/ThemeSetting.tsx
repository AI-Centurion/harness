import { useState } from "react";
import { invoke } from "../transport";
import { applyTheme, THEMES } from "./theme";
import { type Settings } from "./types";
import { type SaveSettings } from "./useSavedSettings";
import { SettingsRow } from "./window/SettingsRow";

// The Theme picker, a round sample of each. set_theme stores the choice; `save` only shows it, as save_settings leaves
// the theme out.
export function ThemeSetting({ settings, save }: { settings: Settings | null; save: SaveSettings }) {
  const [error, setError] = useState<string | null>(null);
  const chosen = THEMES.find((t) => t.id === settings?.theme) ?? THEMES[0];
  const choose = (theme: string) => {
    if (!settings) return;
    const before = settings.theme;
    setError(null);
    applyTheme(theme);
    void save({ theme });
    invoke("set_theme", { theme }).catch((e) => {
      applyTheme(before);
      void save({ theme: before });
      setError(String(e));
    });
  };
  return (
    <>
      <SettingsRow icon="palette" name="Theme" wide>
        <span className="settings-hint">{chosen.label}</span>
        <div className="theme-choices" role="group" aria-label="Theme">
          {THEMES.map((t) => (
            <button
              key={t.id}
              type="button"
              aria-pressed={t === chosen}
              aria-label={t.label}
              title={t.label}
              disabled={!settings}
              style={{ background: t.background }}
              onClick={() => choose(t.id)}
            />
          ))}
        </div>
      </SettingsRow>
      {error && <p className="error">{error}</p>}
    </>
  );
}
