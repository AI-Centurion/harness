import { useState } from "react";
import { HelpTip } from "../../HelpTip";
import { HELP_LINKS } from "../../helpLinks";
import { type Settings } from "../types";
import { type SaveSettings } from "../useSavedSettings";
import { SettingsCard } from "../window/SettingsCard";
import { SettingsRow } from "../window/SettingsRow";

// Which Claude Code plugins each persona's agents load. The organization's load for every agent and cannot be changed
// here; the user's are off for an agent unless its persona is chosen.
export function PluginsCard({ settings, save }: { settings: Settings; save: SaveSettings }) {
  const { org, yours, allowed } = settings.plugins;
  const personas = settings.personas.personas.map((p) => p.name);
  const [open, setOpen] = useState<string | null>(null);
  const has = (persona: string, id: string) => allowed[persona]?.includes(id) ?? false;
  const toggle = (persona: string, id: string) => {
    const list = allowed[persona] ?? [];
    void save({
      plugins: { ...settings.plugins, allowed: { ...allowed, [persona]: has(persona, id) ? list.filter((x) => x !== id) : [...list, id] } },
    });
  };
  return (
    <SettingsCard
      icon="plug"
      tone="ok"
      title="Plugins"
      help={
        <HelpTip about="Plugins" links={[HELP_LINKS.plugins]}>
          <p>A plugin can run code every time an agent starts, so your own plugins are off for Harness's agents unless you turn them on for a persona.</p>
          <p>
            Plugins your organization turns on load for every agent, and only your organization can turn them off. Plugins a repository turns on load
            as the repository says.
          </p>
        </HelpTip>
      }
    >
      {org.length + yours.length === 0 && <SettingsRow name={<span className="settings-hint">No plugins are installed</span>} />}
      {org.map((id) => (
        <SettingsRow key={`org-${id}`} icon="plug" name={id}>
          <span className="settings-badge">On for all, by your organization</span>
        </SettingsRow>
      ))}
      {yours.map((id) => (
        <div key={id}>
          <SettingsRow icon="plug" name={id}>
            <span className="settings-hint">
              On for {personas.filter((p) => has(p, id)).length} of {personas.length}
            </span>
            <button className="close" aria-expanded={open === id} aria-label={`Change who gets ${id}`} onClick={() => setOpen(open === id ? null : id)}>
              {open === id ? "Done" : "Change"}
            </button>
          </SettingsRow>
          {open === id && (
            <div className="settings-choices" role="group" aria-label={`Personas that get ${id}`}>
              {personas.map((p) => (
                <button key={p} aria-pressed={has(p, id)} onClick={() => toggle(p, id)}>
                  {p}
                </button>
              ))}
            </div>
          )}
        </div>
      ))}
    </SettingsCard>
  );
}
