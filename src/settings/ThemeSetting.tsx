import { useState } from "react";
import { invoke } from "../transport";
import { applyTheme, THEMES } from "./theme";
import { type Settings } from "./types";

// The Theme picker. It recolors the app and saves at once, not with Save, so the choice shows while Settings is open.
export function ThemeSetting({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  const [error, setError] = useState<string | null>(null);
  const choose = (theme: string) => {
    if (!settings) return;
    const before = settings.theme;
    setError(null);
    applyTheme(theme);
    setSettings({ ...settings, theme });
    invoke("set_theme", { theme }).catch((e) => {
      applyTheme(before);
      setSettings({ ...settings, theme: before });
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
