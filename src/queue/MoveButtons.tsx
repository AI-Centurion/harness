import { type QueueCall, type QueueItem } from "../util";

// On the phone, where nothing is dragged, Move to top and Move to bottom.
export function MoveButtons({ item, section, n, call, busy }: { item: QueueItem; section: QueueItem[]; n: number; call: QueueCall; busy: boolean }) {
  return (
    <div className="queue-actions">
      <button disabled={busy || n === 0} onClick={() => call("move_queue_item", { id: item.id, before: section[0].id })}>
        Move to top
      </button>
      <button disabled={busy || n === section.length - 1} onClick={() => call("move_queue_item", { id: item.id, before: null })}>
        Move to bottom
      </button>
    </div>
  );
}
