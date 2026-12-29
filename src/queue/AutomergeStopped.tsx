import { type QueueItem } from "../util";

// Why the item's worker stopped its automerge, so the user sees why its pull request waits for them.
export function AutomergeStopped({ item }: { item: QueueItem }) {
  if (!item.automerge_stop_reason) return null;
  return (
    <p className="automerge-stopped" title={item.automerge_stop_reason}>
      Automerge stopped: {item.automerge_stop_reason}
    </p>
  );
}
