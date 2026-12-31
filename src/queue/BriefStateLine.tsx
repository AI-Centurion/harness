import { type QueueItem } from "../util";
import { CATEGORY_LABEL, queueLabel } from "./labels";

// The item's state, then its category and whether it is paused.
export function BriefStateLine({ item }: { item: QueueItem }) {
  return (
    <p className={`queue-state ${item.state}`}>
      {item.pr_merged ? "Merged" : queueLabel(item)}
      {item.category && <span className={`queue-kind kind-${item.category}`}>{CATEGORY_LABEL[item.category]}</span>}
      {item.paused && <span className="queue-kind kind-paused">Paused</span>}
    </p>
  );
}
