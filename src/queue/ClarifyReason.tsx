import { type QueueItem } from "../util";

// A clarify item says why it waits: the worker found the brief wrong, or the triager asked questions.
export function ClarifyReason({ item }: { item: QueueItem }) {
  if (item.state !== "clarify") return null;
  if (item.clarify.length === 0)
    return (
      <>
        <h3>The ticket was wrong</h3>
        <p className="muted">A worker found that this ticket cannot be done as written; its report is below. Nothing starts until a conversation with you settles what to do and sends it back to triage. Starting the conversation…</p>
      </>
    );
  return (
    <>
      <h3>Questions for you</h3>
      <p className="muted">The triager found this item unclear. A conversation asks you its questions, writes your answers into the item's text with you and sends it back to triage. Starting the conversation…</p>
    </>
  );
}
