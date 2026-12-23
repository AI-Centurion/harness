import { useNow } from "../diff/useNow";

const PASSED = ["success", "neutral"];
export const SKIPPED = "skipped";
const describe = (conclusion: string) => (PASSED.includes(conclusion) ? "passed" : conclusion === "failure" ? "failed" : conclusion.replace(/_/g, " "));

// A ✓, ✗ or – for how a run or step ended (GitHub's `conclusion`), and a spinner while it goes on.
export function StateMark({ conclusion }: { conclusion: string | null }) {
  if (conclusion === null) return <span className="spinner" role="img" aria-label="running" />;
  const passed = PASSED.includes(conclusion);
  return (
    <span className={`github-mark ${passed ? "passed" : conclusion === SKIPPED ? "" : "failed"}`} role="img" aria-label={describe(conclusion)}>
      {passed ? "✓" : conclusion === SKIPPED ? "–" : "✗"}
    </span>
  );
}

// "2m 35s", or "35s" under a minute.
export function duration(ms: number) {
  const seconds = Math.max(0, Math.round(ms / 1000));
  return seconds < 60 ? `${seconds}s` : `${Math.floor(seconds / 60)}m ${seconds % 60}s`;
}

// How long a run or step took, counting up while it has no end.
export function TimeTaken({ start, end }: { start: string; end: string | null }) {
  const now = useNow(end === null);
  return <span className="github-time">{duration((end === null ? now : Date.parse(end)) - Date.parse(start))}</span>;
}
