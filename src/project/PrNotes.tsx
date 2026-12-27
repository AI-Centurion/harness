import { type PullRequestPolls } from "./usePullRequestPolls";
import { PrErrors } from "./PrErrors";
import { MergeNotes } from "./MergeNotes";

// The notes above the list: loading, the folders' errors, and what clean-ups after merges left undone.
export function PrNotes({ loaded, repoErrors, polls, pre }: { loaded: boolean; repoErrors: string[]; polls: PullRequestPolls; pre: (cwd: string) => string }) {
  return (
    <>
      {!loaded && !repoErrors.length && <p className="muted">Loading…</p>}
      {repoErrors.map((e) => (
        <p key={e} className="muted error-note" title={e}>{e}</p>
      ))}
      {loaded && <PrErrors errors={polls.prsErrors} pre={pre} />}
      <MergeNotes notes={polls.mergeNotes} onDismiss={polls.dismissNote} />
    </>
  );
}
