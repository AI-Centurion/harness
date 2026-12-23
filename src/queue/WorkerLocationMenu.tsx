import { type QueueCall, type QueueItem, workerLocation } from "../util";
import { inWorking } from "./queueSections";

// Whether where the item's worker runs can still be chosen: no worker has ever started on it, or is starting. Harness
// does a "merged" item itself, and the worker of the ticket a nested one is under does it too, so neither has a choice.
export const canChooseWorkerLocation = (item: QueueItem) =>
  !item.worker_started && !inWorking(item) && !item.archived_at && item.state !== "talking" && item.kind !== "merged" && item.lead_id === null;

// Where the item's worker will run, as a menu. `busy`: a command runs on the item, so the menu is disabled.
export function WorkerLocationMenu({ item, call, busy }: { item: QueueItem; call: QueueCall; busy: boolean }) {
  return (
    <select
      className="queue-badge"
      aria-label="Worker location"
      title="Where the worker runs"
      disabled={busy}
      value={workerLocation(item.text)}
      onChange={(e) => call("set_worker_location", { id: item.id, location: e.target.value })}
    >
      <option value="GitHub">GitHub</option>
      <option value="Mac">Local Mac</option>
    </select>
  );
}
