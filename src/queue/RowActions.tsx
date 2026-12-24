import { type QueueItem } from "../util";
import { type RowContext } from "./rowContext";
import { RetryOrDelete } from "./RetryOrDelete";

// What can be done with an item that stopped: a failed triage or failed or stopped work, retried or deleted.
export function RowActions({ item, env }: { item: QueueItem; env: RowContext }) {
  const { call, onDelete, onArchive } = env;
  const busy = env.busy.items.has(item.id);
  if (item.state === "failed") return <RetryOrDelete error={item.error} busy={busy} onRetry={() => call("retry_queue_item", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state === "work_failed") return <RetryOrDelete error={item.error} busy={busy} onRetry={() => call("retry_work", { id: item.id })} onDelete={() => onDelete(item)} />;
  if (item.state === "stopped") return <RetryOrDelete error={null} busy={busy} onRetry={() => call("retry_work", { id: item.id })} onDelete={() => onDelete(item)} />;
  return null;
}

// The Archive button of an item in review, drawn at the right end of its card's links row.
export function ArchiveAction({ item, env }: { item: QueueItem; env: RowContext }) {
  if (item.state !== "review") return null;
  return (
    <div className="queue-actions">
      <button disabled={env.busy.items.has(item.id)} onClick={() => env.onArchive(item)}>Archive</button>
    </div>
  );
}
