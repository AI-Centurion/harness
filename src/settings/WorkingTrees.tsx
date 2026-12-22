import { type CSSProperties } from "react";
import { type Settings } from "./types";
import { BuildCaches } from "./BuildCaches";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

const TREES_MIN = 4;
const TREES_MAX = 16;
export const clampTrees = (n: number) => Math.min(TREES_MAX, Math.max(TREES_MIN, n));

// The working trees queue workers and conversations share: a field to type the total in and a slider that sets it.
// Typing passes through numbers below 4 ("12" starts with "1"), so the total is clamped when the field loses focus, and
// the slider shows the clamped total meanwhile.
export function WorkingTrees({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  const total = settings?.working_trees_total ?? 8;
  const setTotal = (n: number) => settings && setSettings({ ...settings, working_trees_total: n });
  const shown = clampTrees(total);
  return (
    <>
      <div className="settings-row count-row working-trees">
        <label>
          Working trees{" "}
          <input
            type="number"
            min={TREES_MIN}
            max={TREES_MAX}
            aria-describedby="working-trees-help"
            disabled={!settings}
            value={total}
            onChange={(e) => setTotal(Math.min(TREES_MAX, Math.max(1, Math.floor(Number(e.target.value)) || 1)))}
            onBlur={() => setTotal(shown)}
          />
        </label>
        <HelpTip about="Working trees" id="working-trees-help" links={[HELP_LINKS.worktrees]}>
          <p>
            Each queue item and each conversation that changes files works in a working tree of its own, a separate
            checkout of the repository. Queue workers and conversations take any free one.
          </p>
          <p>The build caches of free working trees are cleared when free disk space falls below 10 GB.</p>
        </HelpTip>
        <input
          type="range"
          min={TREES_MIN}
          max={TREES_MAX}
          aria-label="Working trees in total"
          aria-valuetext={`${shown} working trees`}
          disabled={!settings}
          value={shown}
          style={{ "--fill": `${((shown - TREES_MIN) / (TREES_MAX - TREES_MIN)) * 100}%` } as CSSProperties}
          onChange={(e) => setTotal(Number(e.target.value))}
        />
        {settings?.free_disk_gb != null && settings.recommended_trees != null && (
          <span className="muted">
            free disk space {settings.free_disk_gb} GB / 4 GB = {settings.recommended_trees} working trees
          </span>
        )}
      </div>
      <BuildCaches caches={settings?.build_caches ?? null} />
    </>
  );
}
