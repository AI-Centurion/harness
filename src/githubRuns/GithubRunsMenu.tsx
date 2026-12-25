import { plural } from "../util";
import { RunEntry } from "./RunEntry";
import { StateMark } from "./RunState";
import { RunsDropdown } from "./RunsDropdown";
import { type GithubRun } from "./types";
import { useRepeatedCommand } from "./useRepeatedCommand";

const LIST_MS = 3000;

// The commands item `itemId`'s agent started on GitHub: a button, there while one runs and for the few minutes the
// back end still lists it after, that drops down the list of them. A click on a run opens its steps and their logs.
export function GithubRunsMenu({ itemId }: { itemId: number }) {
  const runs = useRepeatedCommand<GithubRun[]>("item_github_runs", { itemId }, LIST_MS).answer ?? [];
  if (runs.length === 0) return null;
  const running = runs.filter((r) => r.conclusion === null).length;
  const failed = runs.find((r) => r.conclusion !== null && r.conclusion !== "success");
  const [count, state] = running > 0 ? [`${running}`, "running"] : [plural(runs.length, "run", "runs"), "finished"];
  const button = (
    <>
      <StateMark conclusion={running > 0 ? null : (failed?.conclusion ?? "success")} />
      {count} <span className="runs-dropdown-state">{state}</span> on GitHub ▾
    </>
  );
  return (
    <RunsDropdown followKey={`github-runs:${itemId}`} label={`${count} ${state} on GitHub`} panelLabel="Runs on GitHub" button={button}>
      {runs.map((run) => (
        <RunEntry key={run.run_id} itemId={itemId} run={run} />
      ))}
    </RunsDropdown>
  );
}
