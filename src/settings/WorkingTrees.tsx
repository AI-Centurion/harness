import { type Settings } from "./types";
import { type SaveSettingsWhenIdle } from "./useSavedSettings";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";
import { Recommended } from "./AgentsInParallel";
import { SettingsCard } from "./window/SettingsCard";

const TREES_MIN = 4;
const TREES_MAX = 16;
export const clampTrees = (n: number) => Math.min(TREES_MAX, Math.max(TREES_MIN, n));

// How many working trees queue workers and conversations share.
export function WorkingTrees({ settings, saveWhenIdle }: { settings: Settings | null; saveWhenIdle: SaveSettingsWhenIdle }) {
  const total = clampTrees(settings?.working_trees_total ?? 8);
  return (
    <SettingsCard
      icon="branch"
      tone="series-1"
      title="Working trees"
      help={
        <HelpTip about="Working trees" id="working-trees-help" links={[HELP_LINKS.worktrees]}>
          <p>
            Each queue item and each conversation that changes files works in a working tree of its own, a separate checkout of the repository.
            The recommended number is the free disk space divided by 4 GB.
          </p>
          <p>The build caches of free working trees are cleared when less than 10 GB is free.</p>
        </HelpTip>
      }
      end={
        <>
          <input
            type="range"
            min={TREES_MIN}
            max={TREES_MAX}
            aria-label="Working trees"
            aria-valuetext={`${total} working trees`}
            aria-describedby="working-trees-help"
            disabled={!settings}
            value={total}
            onChange={(e) => saveWhenIdle({ working_trees_total: Number(e.target.value) })}
          />
          <output>
            <strong>{total}</strong>
          </output>
        </>
      }
    >
      {settings?.free_disk_gb != null && settings.recommended_trees != null && (
        <Recommended what={`${settings.free_disk_gb} GB of free disk space`} count={settings.recommended_trees} />
      )}
    </SettingsCard>
  );
}
