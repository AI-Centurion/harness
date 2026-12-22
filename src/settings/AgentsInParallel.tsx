import { type Settings } from "./types";
import { HelpTip } from "../HelpTip";

// How many queue items are worked on at once, next to the number this Mac's memory allows for.
export function AgentsInParallel({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  return (
    <div className="settings-row count-row">
      <label>
        Agents in parallel{" "}
        <input
          type="number"
          min={1}
          aria-describedby="agents-at-once-help"
          disabled={!settings}
          value={settings?.agents_at_once ?? 1}
          onChange={(e) => settings && setSettings({ ...settings, agents_at_once: Math.max(1, Math.floor(Number(e.target.value)) || 1) })}
        />
      </label>
      <HelpTip about="Agents in parallel" id="agents-at-once-help">
        How many queue items are worked on at the same time, across all projects. Each runs its own Claude Code.
      </HelpTip>
      {settings?.ram_gb != null && settings.recommended_agents != null && (
        <span className="muted">
          recommended: RAM {settings.ram_gb} GB / 4 = {settings.recommended_agents}
        </span>
      )}
    </div>
  );
}
