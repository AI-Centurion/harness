import { useFollowedState } from "../follow/screenStates";
import { type Run } from "./types";
import { RunMark, type RunResult } from "./RunMark";
import { describeCheckRuns, overallResult, resultOf } from "./describeCheckRuns";

// The order of the bar's segments, one a check.
const BAR_ORDER: RunResult[] = ["passed", "failed", "cancelled", "running"];

// How many checks passed, with the time they have taken and a bar; pressed, it lists every check. Shut, it still names
// the ones that failed or were cancelled.
export function CheckRunsPanel({ runs, elapsed }: { runs: Run[]; elapsed: string }) {
  const [open, setOpen] = useFollowedState("checks", false);
  const listed = open ? runs : runs.filter((r) => ["failed", "cancelled"].includes(resultOf(r)));
  const segments = BAR_ORDER.flatMap((result) => runs.map(resultOf).filter((r) => r === result));
  return (
    <div className="checks-panel">
      <button className="checks-toggle" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <RunMark name="Checks" result={overallResult(runs)} />
        <span className="checks-count">{describeCheckRuns(runs)}</span>
        {elapsed && <span className="muted checks-timer">{elapsed}</span>}
        <span className="muted" aria-hidden="true">
          {open ? "▴" : "▾"}
        </span>
      </button>
      <div className="checks-bar" aria-hidden="true">
        {segments.map((result, i) => (
          <i key={i} className={result} />
        ))}
      </div>
      {listed.length > 0 && (
        <ul className="muted checks-list" aria-label="Checks">
          {listed.map((r, i) => (
            <li key={`${i} ${r.name}`} className={resultOf(r)}>
              <RunMark name={r.name} result={resultOf(r)} />
              <span>{r.state === "running" ? r.step : r.name}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
