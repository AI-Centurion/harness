import { type QueueCall, type QueueItem } from "../util";

// A queued item's Request changes, Overnight and Pause.
export function QueuedButtons({ item, call, busy }: { item: QueueItem; call: QueueCall; busy: boolean }) {
  return (
    <>
      <button className="primary" disabled={busy} onClick={() => call("hold_queue_item", { id: item.id })}>Request changes</button>
      <button aria-pressed={item.overnight} disabled={busy} onClick={() => call("set_queue_item_overnight", { id: item.id, on: !item.overnight })}>
        {item.overnight ? "Overnight: starts between 1 and 4 am when nothing else is in progress" : "Overnight"}
      </button>
      <button aria-pressed={item.paused} disabled={busy} onClick={() => call("set_queue_item_paused", { id: item.id, on: !item.paused })}>
        {item.paused ? "Resume" : "Pause"}
      </button>
    </>
  );
}
