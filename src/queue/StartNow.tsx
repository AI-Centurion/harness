import { type QueueCall, type QueueItem } from "../util";

// "Do it now": its worker starts in the back end, and the button says so while the command runs and until the worker
// runs. `running`: the command running on the item, if any; any of them disables the button.
export function StartNow({ item, call, running }: { item: QueueItem; call: QueueCall; running: string | undefined }) {
  const starting = running === "start_queue_item_now" || item.starting;
  return (
    <button disabled={!!running || item.starting} onClick={() => call("start_queue_item_now", { id: item.id })}>
      {starting ? "Starting…" : "Do it now"}
    </button>
  );
}
