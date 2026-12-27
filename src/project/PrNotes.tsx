import { type PullRequestPolls } from "./usePullRequestPolls";
import { MergeNotes } from "./MergeNotes";

// The notes above the list: loading, until a folder's repository is read or a failure shows on the heading
// (PrErrorsWarning), and what clean-ups after merges left undone.
export function PrNotes({ loading, polls }: { loading: boolean; polls: PullRequestPolls }) {
  return (
    <>
      {loading && <p className="muted">Loading…</p>}
      <MergeNotes notes={polls.mergeNotes} onDismiss={polls.dismissNote} />
    </>
  );
}
