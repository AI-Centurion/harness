import { openLink } from "../util";
import { RunSteps } from "./RunSteps";
import { StateMark, TimeTaken } from "./RunState";
import { type GithubRun } from "./types";
import { useFollowedState } from "../follow/screenStates";

// One run of the list: its command, state and time, and a link to it on GitHub. A click opens its steps below.
export function RunEntry({ itemId, run }: { itemId: number; run: GithubRun }) {
  const [open, setOpen] = useFollowedState(`github-run:${run.run_id}`, false);
  return (
    <li>
      <div className="github-run">
        <button className="run-row" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
          <StateMark conclusion={run.conclusion} />
          <code title={run.command}>{run.command}</code>
          <TimeTaken start={run.started_at} end={run.finished_at} />
        </button>
        <button className="github-run-link" aria-label={`Open ${run.command} on GitHub`} onClick={() => openLink(run.url, true)}>
          GitHub ↗
        </button>
      </div>
      {open && <RunSteps itemId={itemId} runId={run.run_id} runUrl={run.url} />}
    </li>
  );
}
