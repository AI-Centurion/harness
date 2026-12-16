import { type ArchivedItem, itemTitle } from "../util";
import type { OpenArchived } from "../metrics";

// One archived item in the queue's Archive: only its title; a click opens it in the middle pane.
export function ArchivedRow({ item, group, open, onOpen }: { item: ArchivedItem; group: number; open: boolean; onOpen: (o: OpenArchived) => void }) {
  return (
    <div data-id={item.id} className={open ? "queue-item archived open" : "queue-item archived"}>
      <button className="queue-title" aria-current={open || undefined} onClick={() => onOpen({ item, group })}>
        <span className="muted">T{item.id}</span> {itemTitle(item)}
      </button>
    </div>
  );
}
