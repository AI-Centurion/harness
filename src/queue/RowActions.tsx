import { type QueueItem } from "../util";
import { type RowContext } from "./rowContext";
import { RetryOrDelete } from "./RetryOrDelete";

// What can be done with an item that stopped: a failed triage or failed or stopped work, retried or deleted; a
// proposed item, added or discarded; an item in review, archived.
export function RowActions({ item, env }: { item: QueueItem; env: RowContext }) {
  const { call, onDelete, onArchive } = env;
  const busy = env.busy.items.has(item.id);
  if (item.state === "failed") return <RetryOrDelete error={item.error} busy={busy} onRetry={() => call("retry_queue_item", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state === "work_failed") return <RetryOrDelete error={item.error} busy={busy} onRetry={() => call("retry_work", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state === "stopped") return <RetryOrDelete error={null} busy={busy} onRetry={() => call("retry_work", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state === "review") {
    return (
      <div className="queue-actions">
        <button disabled={busy} onClick={() => onArchive(item)}>Archive</button>
      </div>
    );
  }
  if (item.state !== "proposed") return null;
  return (
    <div className="queue-actions">
      <button disabled={busy} onClick={() => call("confirm_queue_item", { id: item.id })}>Add</button>
      <button disabled={busy} onClick={() => call("delete_queue_item", { id: item.id })}>Discard</button>
    </div>
  );
}
