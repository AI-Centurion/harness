import { useState } from "react";
import { invoke } from "../transport";
import { applyTheme, THEMES } from "./theme";
import { type Settings } from "./types";
import { type SaveSettings } from "./useSavedSettings";

// The Theme picker. set_theme stores the choice; `save` only shows it, as save_settings leaves the theme out.
export function ThemeSetting({ settings, save }: { settings: Settings | null; save: SaveSettings }) {
  const [error, setError] = useState<string | null>(null);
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
      <div className="settings-row">
        <label>
          Theme{" "}
          <select disabled={!settings} value={settings?.theme ?? THEMES[0].id} onChange={(e) => choose(e.target.value)}>
            {THEMES.map((t) => (
              <option key={t.id} value={t.id}>
                {t.label}
              </option>
            ))}
          </select>
        </label>
      </div>
      {error && <p className="error">{error}</p>}
    </>
  );
}
