import { type ReactNode } from "react";
import { SadPanda, type QueueItem } from "../util";
import { ItemBadges } from "./ItemBadges";
import { blockerText, type RowContext } from "./rowContext";

// The menus of an item waiting for a worker, and what it waits for.
export function WaitingMeta({ item, env, state }: { item: QueueItem; env: RowContext; state: ReactNode }) {
  const blocked = blockerText(item, env.items);
  return (
    <div className="queue-meta">
      <span className="queue-lead">
        {state}
        <ItemBadges item={item} personas={env.personas} call={env.call} busy={env.busy.items.has(item.id)}>
          {blocked && (
            <span className="queue-blocked" title={blocked} aria-label={blocked} role="img">
              <SadPanda />
            </span>
          )}
        </ItemBadges>
      </span>
    </div>
  );
}
