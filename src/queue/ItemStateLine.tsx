import { COMPACTING, type QueueItem } from "../util";
import { CATEGORY_LABEL, QUEUE_LABEL, queueLabel } from "./labels";
import { inNextOrOvernight, inWorking } from "./queueSections";

// Whether the row's section heading already says the item's state.
function sectionShowsState(item: QueueItem) {
  if (item.starting) return false;
  if (item.state === "queued") return inNextOrOvernight(item);
  if (item.state === "working") return inWorking(item);
  return item.state === "review" || item.state === "clarify";
}

function archivedLabel(item: QueueItem) {
  if (item.deleted) return "Discarded";
  return item.kind === "conversation" ? QUEUE_LABEL.talking : null;
}

const stateLabel = (item: QueueItem) => {
  if (item.archived_at) return archivedLabel(item);
  if (item.starting) return "Starting";
  if (item.pr_merged) return "Merged";
  return sectionShowsState(item) ? null : queueLabel(item);
};

// A row's state (unless its section shows it) and kinds, and what its triager is doing, or that its agent is compacting its conversation.
export function ItemStateLine({ item }: { item: QueueItem }) {
  const triaging = item.state === "triaging";
  const step = triaging ? item.step : item.agent_compacting ? COMPACTING : null;
  const label = stateLabel(item);
  const busy = triaging || item.starting || item.agent_compacting;
  if (!busy && !label && !item.category && !item.paused) return null;
  return (
    <div className="queue-state">
      {busy && <span className="spinner" aria-hidden="true" />}
      {label}
      {step && <span className="queue-step">{label && ": "}{step}</span>}
      {item.category && <span className={`queue-kind kind-${item.category}`}>{CATEGORY_LABEL[item.category]}</span>}
      {item.paused && <span className="queue-kind kind-paused">Paused</span>}
    </div>
  );
}
