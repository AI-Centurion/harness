import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { CopyBox } from "../markdown";
import type { TrimmedSize } from "./PromptSizeList";
import { PromptColumns, type PromptDiff } from "./PromptColumns";

// What the back end gives the Raw prompt tab (worker_files.rs `raw_prompt`): the first request before and after the
// proxy trimmed it, or why there are no copies of it and what the agent started with, rebuilt from the files.
export type RawPromptAnswer = ({ kind: "copies" } & PromptDiff) | { kind: "noCopies"; reason: string; text: string };

// The Raw prompt tab of item `itemId`'s agent: its first request before and after trimming side by side, whose sizes
// it gives `onTrimmed` for the tab's tooltip, or why there are no copies above the rebuilt text.
export function RawPrompt({ itemId, onTrimmed }: { itemId: number; onTrimmed: (size: TrimmedSize) => void }) {
  const [answer, setAnswer] = useState<RawPromptAnswer | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setError(null);
    invoke<RawPromptAnswer>("raw_prompt", { itemId }).then((a) => {
      setAnswer(a);
      if (a?.kind === "copies") onTrimmed(a);
    }, (e) => setError(String(e)));
  }, [itemId]);
  return (
    <div className="log raw-prompt" tabIndex={0} aria-label="Raw prompt">
      {error ? (
        <p className="error">{error}</p>
      ) : answer === null ? (
        <p className="muted">Loading…</p>
      ) : answer.kind === "copies" ? (
        <PromptColumns diff={answer} />
      ) : (
        <>
          <p className="raw-prompt-note">{answer.reason} Below is what it started with, rebuilt from the files Claude Code reads.</p>
          <CopyBox text={answer.text}>
            <pre>{answer.text}</pre>
          </CopyBox>
        </>
      )}
    </div>
  );
}
