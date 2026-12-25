import { type PullRequestDiff } from "./types";
import { useNow } from "./useNow";
import { formatChecksElapsed } from "./checksClock";
import { CheckRunsPanel } from "./CheckRunsPanel";
import { ChecksMark } from "./ChecksMark";

export const showsChecks = (checks: PullRequestDiff["checks"]) => (checks.runs ?? []).some((r) => r.result !== "skipped") || checks.state === "failed";

// The check runs with the time they have taken, or which checks failed when GitHub lists no runs.
export function CheckRuns({ checks }: { checks: PullRequestDiff["checks"] }) {
  const all = checks.runs ?? [];
  const running = all.some((r) => r.state === "running");
  const now = useNow(running);
  const runs = all.filter((r) => r.result !== "skipped");
  return (
    <>
      {runs.length > 0 && <CheckRunsPanel runs={runs} elapsed={formatChecksElapsed(runs, running ? now : null)} />}
      {checks.state === "failed" && runs.length === 0 && (
        <div className="muted">
          <ChecksMark checks={checks} conflict={false} gap={false} /> Checks failed: {checks.failing.join(", ")}
        </div>
      )}
    </>
  );
}
