import { type QueueCall, type QueueItem } from "../util";

// The 🔥 for an item whose pull request merges by itself once its checks pass and its worker has finished.
export function AutomergeFlame({ item }: { item: QueueItem }) {
  if (!item.automerge) return null;
  return (
    <span className="automerge" title={item.automerge_reason ?? "Safe to merge automatically after deklonk"} aria-label="Auto-mergeable" role="img">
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
