import { type QueueCall, type QueueItem } from "../util";

// Retry for a failed triage, or for work that failed or was stopped; nothing in any other state.
export function RetryButton({ item, call, busy }: { item: QueueItem; call: QueueCall; busy: boolean }) {
  if (item.state === "failed") return <button disabled={busy} onClick={() => call("retry_queue_item", { id: item.id })}>Retry</button>;
  if (item.state === "work_failed" || item.state === "stopped") return <button disabled={busy} onClick={() => call("retry_work", { id: item.id })}>Retry</button>;
  return null;
}
