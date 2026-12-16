import { GitHubIcon } from "../icons";
import { type Run } from "./types";
import { RunMark } from "./RunMark";

export function CheckRunsRow({ runs, elapsed }: { runs: Run[]; elapsed: string }) {
  return (
    <div className="muted busy-row checks-row">
      {elapsed && <span className="checks-timer">{elapsed}</span>}
      <span className="busy-icon" role="img" aria-label="GitHub checks" title="GitHub checks">
        <GitHubIcon />
      </span>
      {runs.map((r, i) => (
        <span key={`${i} ${r.name}`} className="check-run">
          <RunMark name={r.name} result={r.result ?? r.state} />
          {r.state === "running" ? r.step : r.name}
        </span>
      ))}
    </div>
  );
}
