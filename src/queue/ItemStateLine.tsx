import { COMPACTING, type QueueItem } from "../util";
import { CATEGORY_LABEL, QUEUE_LABEL } from "./labels";

const stateLabel = (item: QueueItem) => (item.starting ? "Starting" : QUEUE_LABEL[item.state]);

// A row's number, state and kinds, and what its triager is doing, or that its agent is compacting its conversation.
export function ItemStateLine({ item }: { item: QueueItem }) {
  const triaging = item.state === "triaging";
  const step = triaging ? item.step : item.agent_compacting ? COMPACTING : null;
  return (
    <div className="queue-state">
      T{item.id}{" "}
      {(triaging || item.starting || item.agent_compacting) && <span className="spinner" aria-hidden="true" />}
      {stateLabel(item)}
      {step && <span className="queue-step">: {step}</span>}
      {item.category && <span className={`queue-kind kind-${item.category}`}>{CATEGORY_LABEL[item.category]}</span>}
      {item.overnight && <span className="queue-kind kind-overnight">Overnight</span>}
      {item.paused && <span className="queue-kind kind-paused">Paused</span>}
    </div>
  );
}
