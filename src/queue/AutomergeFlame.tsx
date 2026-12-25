import { type MergeWithoutUserReason, type QueueCall, type QueueItem } from "../util";

// What the 🔥 names for each reason a ticket's pull request merges without the user: a short label and a tooltip,
// both true before and after the merge.
const REASONS: Record<MergeWithoutUserReason, { label: string; tooltip: (item: QueueItem) => string }> = {
  automerge: { label: "automerge on", tooltip: (item) => `Automerge is on: ${item.automerge_reason ?? "safe to merge automatically after deklonk"}` },
  code_quality: { label: "code quality ticket", tooltip: () => "Code quality ticket: Harness merges its pull request once the checks pass." },
  harness_wait: { label: "merge pressed", tooltip: () => "You pressed merge: Harness merges the pull request once its checks pass." },
  github_auto_merge: { label: "GitHub auto-merge", tooltip: () => "You turned on GitHub's auto-merge: GitHub merges the pull request once its checks pass." },
};

// The 🔥 for a ticket whose pull request merges, or merged, with nothing more from the user; its tooltip says why.
export function AutomergeFlame({ item }: { item: QueueItem }) {
  const reason = item.merge_without_user_reason && REASONS[item.merge_without_user_reason];
  if (!reason) return null;
  return (
    <span className="automerge" title={reason.tooltip(item)} aria-label={`Merges by itself: ${reason.label}`} role="img">
      🔥
    </span>
  );
}

// The 🔥 as a button that turns the item's automerge on and off (`set_automerge`): gray and faint while off.
export function AutomergeToggle({ item, call, busy }: { item: QueueItem; call: QueueCall; busy: boolean }) {
  return (
    <button
      className="automerge automerge-toggle"
      aria-pressed={item.automerge}
      aria-label="Automerge"
      title="This will merge when all checks pass and the agent has finished."
      disabled={busy}
      onClick={() => call("set_automerge", { id: item.id, on: !item.automerge })}
    >
      🔥
    </button>
  );
}
