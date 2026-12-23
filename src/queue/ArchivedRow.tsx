import { type ArchivedItem, itemTitle } from "../util";
import type { OpenArchived } from "../metrics";
import { AutomergeFlame } from "./AutomergeFlame";
import { ItemLinks } from "./ItemLinks";
import { ItemStateLine } from "./ItemStateLine";
import { type RowContext } from "./rowContext";
import { WorkerMeta } from "./WorkerMeta";

// One archived item in the queue's Archive, laid out as a live item's row or tile (QueueRow.tsx); a click
// opens it in the middle pane.
export function ArchivedRow({ item, group, open, onOpen, env }: { item: ArchivedItem; group: number; open: boolean; onOpen: (o: OpenArchived) => void; env: RowContext }) {
  const show = () => onOpen({ item, group });
  const className = open ? "queue-item archived open" : "queue-item archived";
  if (env.grid)
    return (
      <div data-id={item.id} className={className} onClick={show}>
        <span className="muted">T{item.id}</span> <AutomergeFlame item={item} />
        {itemTitle(item)}
      </div>
    );
  return (
    <div data-id={item.id} className={className} onClick={show}>
      <div className="queue-body">
        <WorkerMeta item={item} env={env} state={<ItemStateLine item={item} />} />
        <button
          className="queue-title"
          aria-current={open || undefined}
          onClick={(e) => {
            e.stopPropagation();
            show();
          }}
        >
          <AutomergeFlame item={item} />
          {itemTitle(item)}
        </button>
      </div>
      <ItemLinks item={item} env={{ ...env, onOpen: show }} />
    </div>
  );
}
