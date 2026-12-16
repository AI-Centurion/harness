import { type ReactNode } from "react";
import { type QueueItem } from "../util";
import { type RowContext } from "./rowContext";

// The model, persona and size of an item whose worker runs.
export function WorkerMeta({ item, env, state }: { item: QueueItem; env: RowContext; state: ReactNode }) {
  return (
    <div className="queue-meta">
      <span className="queue-lead">
        {state}
        <span className="queue-badges">
          {[item.model, item.persona, item.size].filter(Boolean).map((t) => (
            <span key={t} className={t === item.model ? "queue-badge model" : "queue-badge"}>
              {t}
            </span>
          ))}
        </span>
      </span>
    </div>
  );
}
