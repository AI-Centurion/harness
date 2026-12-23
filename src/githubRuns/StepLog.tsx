import { useLayoutEffect, useRef } from "react";
import { useRepeatedCommand } from "./useRepeatedCommand";

const LOG_MS = 5000;

// The log of a step that has ended, at its last lines. GitHub has it some seconds after the end, so it is asked for
// until then.
export function StepLog(step: { itemId: number; runId: number; jobId: number; step: number }) {
  const { answer: log, error } = useRepeatedCommand<string | null>("github_step_log", step, LOG_MS, (a) => a !== null);
  const text = useRef<HTMLPreElement>(null);
  useLayoutEffect(() => {
    if (text.current) text.current.scrollTop = text.current.scrollHeight;
  }, [log]);
  if (log == null) return error ? <p className="error">{error}</p> : <p className="muted">Loading the log…</p>;
  return (
    <pre ref={text} className="github-log" tabIndex={0} aria-label="Step log">
      {log || "This step wrote nothing."}
    </pre>
  );
}
