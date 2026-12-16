import { type QueueItem } from "../util";
import { CATEGORY_LABEL, QUEUE_LABEL } from "./labels";

// The item's state, then its category and whether it waits for the night or is paused.
export function BriefStateLine({ item }: { item: QueueItem }) {
  return (
    <p className={`queue-state ${item.state}`}>
      {QUEUE_LABEL[item.state]}
      {item.category && <span className={`queue-kind kind-${item.category}`}>{CATEGORY_LABEL[item.category]}</span>}
      {item.overnight && <span className="queue-kind kind-overnight">Overnight</span>}
      {item.paused && <span className="queue-kind kind-paused">Paused</span>}
    </p>
  );
}
