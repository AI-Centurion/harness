import { type CSSProperties } from "react";
import { AgentIcon, ConversationIcon } from "../icons";
import { type Settings } from "./types";
import { BuildCaches } from "./BuildCaches";

const TREES_MIN = 4;
const TREES_MAX = 16;
export const clampTrees = (n: number) => Math.min(TREES_MAX, Math.max(TREES_MIN, n));

// The total of working trees, and a slider that splits it between the queue workers' pool (left, green) and the
// conversations' pool (right, orange). Typing a total in passes through numbers below 4 ("12" starts with "1"), so the
// total is clamped when the field loses focus, and the split only by a total in range.
export function WorkingTrees({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  const total = settings?.working_trees_total ?? 8;
  const workers = Math.min(settings?.worker_trees ?? 4, total);
  const setTotal = (n: number) =>
    settings && setSettings({ ...settings, working_trees_total: n, worker_trees: n >= TREES_MIN ? Math.min(settings.worker_trees, n) : settings.worker_trees });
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
            onBlur={() => setTotal(clampTrees(total))}
          />
        </label>
        <span className="split">
          <AgentIcon label="Queue workers" />
          <span className="split-count agent-count">{workers}</span>
          <input
            type="range"
            min={0}
            max={total}
            aria-label="Working trees for queue workers"
            aria-valuetext={`${workers} for queue workers, ${total - workers} for conversations`}
            disabled={!settings}
            value={workers}
            style={{ "--split": `${total ? (workers / total) * 100 : 0}%` } as CSSProperties}
            onChange={(e) => settings && setSettings({ ...settings, worker_trees: Number(e.target.value) })}
          />
          <span className="split-count chat-count">{total - workers}</span>
          <ConversationIcon />
        </span>
        {settings?.free_disk_gb != null && settings.recommended_trees != null && (
          <span className="muted">
            free disk space {settings.free_disk_gb} GB / 4 GB = {settings.recommended_trees} working trees
          </span>
        )}
      </div>
      <p id="working-trees-help" className="muted">
        Each queue item and each conversation that changes files works in a working tree of its own, a separate checkout
        of the repository. The slider splits them between queue workers (left) and conversations (right).
      </p>
      <BuildCaches caches={settings?.build_caches ?? null} />
    </>
  );
}
