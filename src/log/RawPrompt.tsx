import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { CopyBox } from "../markdown";
import { PromptSizeDonut } from "./PromptSizeDonut";
import { PromptColumns, type PromptDiff } from "./PromptColumns";

// What the back end gives the Raw prompt tab (worker_files.rs `raw_prompt`): the first request before and after the
// proxy trimmed it, or why there are no copies of it and what the agent started with, rebuilt from the files.
export type RawPromptAnswer = ({ kind: "copies" } & PromptDiff) | { kind: "noCopies"; reason: string; text: string };

// The Raw prompt tab of item `itemId`'s agent: the size of what it started with at the top, then its first request
// before and after trimming side by side, or why there are no copies above the rebuilt text.
export function RawPrompt({ itemId }: { itemId: number }) {
  const [answer, setAnswer] = useState<RawPromptAnswer | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setError(null);
    invoke<RawPromptAnswer>("raw_prompt", { itemId }).then(setAnswer, (e) => setError(String(e)));
  }, [itemId]);
  return (
    <div className="log raw-prompt" tabIndex={0} aria-label="Raw prompt">
      <div className="raw-prompt-head">
        <PromptSizeDonut itemId={itemId} />
        {answer?.kind === "copies" && (
          <span className="muted">
            Before trimming: {answer.beforeCharacters.toLocaleString()} characters · After: {answer.afterCharacters.toLocaleString()}
          </span>
        )}
      </div>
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
