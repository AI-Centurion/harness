import { type QueueItem } from "../util";
import { Markdown } from "../markdown";

// The brief and the model picked for it, or that a proposed item has none yet.
export function BriefText({ item, brief }: { item: QueueItem; brief: string | null }) {
  if (item.state === "proposed" && !item.description) return <p className="muted">Not written yet.</p>;
  return (
    <>
      {(item.model || item.model_reason) && <p className="muted">Model: {[item.model, item.model_reason].filter(Boolean).join(" — ")}</p>}
      {item.description && <p className="muted">Auto-merge: {[item.automerge ? "yes" : "no", item.automerge_reason].filter(Boolean).join(" — ")}</p>}
      {brief ? <Markdown text={brief} /> : <p className="muted">No ticket.</p>}
    </>
  );
}
