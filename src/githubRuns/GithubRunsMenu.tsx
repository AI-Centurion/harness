import { useEffect, useRef } from "react";
import { useDismiss } from "../diff/useDismiss";
import { plural } from "../util";
import { RunEntry } from "./RunEntry";
import { StateMark } from "./RunState";
import { type GithubRun } from "./types";
import { useRepeatedCommand } from "./useRepeatedCommand";
import { useFollowedState } from "../follow/screenStates";

const LIST_MS = 3000;

// The commands item `itemId`'s agent started on GitHub: a button, there while one runs and for the few minutes the
// back end still lists it after, that drops down the list of them. A click on a run opens its steps and their logs.
export function GithubRunsMenu({ itemId }: { itemId: number }) {
  const [open, setOpen] = useFollowedState(`github-runs:${itemId}`, false);
  const box = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const runs = useRepeatedCommand<GithubRun[]>("item_github_runs", { itemId }, LIST_MS).answer ?? [];
  useDismiss(open, () => setOpen(false), box);
  // The panel takes the focus, so Escape closes it and does not reach the log, where it stops the agent.
  useEffect(() => {
    if (open) panel.current?.focus();
  }, [open]);
  if (runs.length === 0) return null;
  const running = runs.filter((r) => r.conclusion === null).length;
  const failed = runs.find((r) => r.conclusion !== null && r.conclusion !== "success");
  const [count, state] = running > 0 ? [`${running}`, "running"] : [plural(runs.length, "run", "runs"), "finished"];
  return (
    <div
      ref={box}
      className="github-runs"
      onKeyDown={(e) => {
        if (e.key !== "Escape" || !open) return;
        e.preventDefault();
        trigger.current?.focus();
      }}
    >
      <button
        ref={trigger}
        className="github-runs-button"
        aria-label={`${count} ${state} on GitHub`}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      >
        <StateMark conclusion={running > 0 ? null : (failed?.conclusion ?? "success")} />
        {count} <span className="github-runs-state">{state}</span> on GitHub ▾
      </button>
      {open && (
        <div ref={panel} className="github-runs-panel" role="dialog" aria-label="Runs on GitHub" tabIndex={-1}>
          <ul>
            {runs.map((run) => (
              <RunEntry key={run.run_id} itemId={itemId} run={run} />
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}
