import { type QueueItem } from "../util";

// The 🔥 for an item the triager judged safe to merge without a person reading it, once deklonked and green.
export function AutomergeFlame({ item }: { item: QueueItem }) {
  if (!item.automerge) return null;
  return (
    <span className="automerge" title={item.automerge_reason ?? "Safe to merge automatically after deklonk"} aria-label="Auto-mergeable" role="img">
      🔥
    </span>
  );
}
