import { type Settings } from "./types";
import { type SaveSettingsWhenIdle } from "./useSavedSettings";
import { HelpTip } from "../HelpTip";
import { SettingsCard } from "./window/SettingsCard";
import { SettingsRow } from "./window/SettingsRow";

// How many queue items are worked on at once, over the number this Mac's memory allows for.
export function AgentsInParallel({ settings, saveWhenIdle }: { settings: Settings | null; saveWhenIdle: SaveSettingsWhenIdle }) {
  return (
    <SettingsCard
      icon="robot"
      tone="ok"
      title="Agents in parallel"
      help={
        <HelpTip about="Agents in parallel" id="agents-at-once-help">
          How many queue items are worked on at the same time, across all projects. Each runs its own Claude Code. The recommended number is this
          Mac's memory divided by 4 GB.
        </HelpTip>
      }
      end={
        <input
          type="number"
          min={1}
          aria-label="Agents in parallel"
          aria-describedby="agents-at-once-help"
          disabled={!settings}
          value={settings?.agents_at_once ?? 1}
          onChange={(e) => saveWhenIdle({ agents_at_once: Math.max(1, Math.floor(Number(e.target.value)) || 1) })}
        />
      }
    >
      {settings?.ram_gb != null && settings.recommended_agents != null && (
        <Recommended what={`${settings.ram_gb} GB of memory`} count={settings.recommended_agents} />
      )}
    </SettingsCard>
  );
}

// A row with the number that suits what this Mac has of `what`.
export function Recommended({ what, count }: { what: string; count: number }) {
  return (
    <SettingsRow name={<span className="settings-hint">Recommended for {what}</span>}>
      <strong>{count}</strong>
    </SettingsRow>
  );
}
