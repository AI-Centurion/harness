import { type ReactNode } from "react";
import { SadPanda, type QueueItem } from "../util";
import { blockerText, type RowContext } from "./rowContext";

// The state of an item waiting for a worker, and what it waits for. Its model, persona and size change in its brief.
export function WaitingMeta({ item, env, state }: { item: QueueItem; env: RowContext; state: ReactNode }) {
  const blocked = blockerText(item, env.items);
  return (
    <div className="queue-meta">
      <span className="queue-lead">
        {state}
        {blocked && (
          <span className="queue-blocked" title={blocked} aria-label={blocked} role="img">
            <SadPanda />
          </span>
        )}
      </span>
    </div>
  );
}
