import { hasWorker, type QueueItem } from "../util";
import { ItemStateLine } from "./ItemStateLine";
import { type RowContext } from "./rowContext";
import { WorkerMeta } from "./WorkerMeta";
import { WaitingMeta } from "./WaitingMeta";

// The states, besides queued and held, that an item waits in under Overnight with no worker: marked overnight after it
// stopped or failed, its triage failed, or a worker proposed it.
const OVERNIGHT_WAITING: QueueItem["state"][] = ["stopped", "work_failed", "failed", "proposed"];

// Whether an item's model, persona and size can be changed: it waits for a worker, in Next or in Overnight.
export const hasMenus = (item: QueueItem) =>
  item.state === "queued" || item.state === "hold" || (item.overnight && OVERNIGHT_WAITING.includes(item.state));

export function RowMeta({ item, env }: { item: QueueItem; env: RowContext }) {
  const state = <ItemStateLine item={item} />;
  if (hasWorker(item)) return <WorkerMeta item={item} env={env} state={state} />;
  if (hasMenus(item)) return <WaitingMeta item={item} env={env} state={state} />;
  return (
    <div className="queue-meta">
      <span className="queue-lead">{state}</span>
    </div>
  );
}
