import { useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { type QueueCall, type QueueItem } from "../util";
import { Markdown } from "../markdown";
import { DictatedTextarea } from "../dictation";

// The brief, the model picked for it and the triager's advice on automerge (the title's flame turns it on), or that a proposed item has none yet. An `editable` item's brief opens for
// editing when clicked (`TicketEditor`).
export function BriefText({ item, brief, call, running, editable }: { item: QueueItem; brief: string | null; call: QueueCall; running: string | undefined; editable: boolean }) {
  if (item.state === "proposed" && !item.description) return <p className="muted">Not written yet.</p>;
  const ticket = brief ? <Markdown text={brief} /> : <p className="muted">No ticket.</p>;
  return (
    <>
      {(item.model || item.model_reason) && <p className="muted">Model: {[item.model, item.model_reason].filter(Boolean).join(" — ")}</p>}
      {item.automerge_reason && <p className="muted">Automerge advice: {item.automerge_reason}</p>}
      {editable ? <EditableTicket item={item} brief={brief} call={call} busy={!!running} ticket={ticket} /> : ticket}
    </>
  );
}

// The brief, shown until clicked, then in `TicketEditor` until saved or cancelled.
function EditableTicket({ item, brief, call, busy, ticket }: { item: QueueItem; brief: string | null; call: QueueCall; busy: boolean; ticket: ReactNode }) {
  const [draft, setDraft] = useState<string | null>(null);
  if (draft === null) return <ClickToEdit onOpen={() => setDraft(brief ?? "")}>{ticket}</ClickToEdit>;
  return <TicketEditor item={item} draft={draft} setDraft={setDraft} call={call} busy={busy} />;
}

// The brief as a button that opens it for editing, by a click or Enter; a click on a link, or one that ends selecting
// text, leaves it shown.
function ClickToEdit({ onOpen, children }: { onOpen: () => void; children: ReactNode }) {
  const click = (e: MouseEvent) => {
    if ((e.target as Element).closest("a") || window.getSelection()?.toString()) return;
    onOpen();
  };
  const key = (e: KeyboardEvent) => {
    if (e.key !== "Enter" || e.target !== e.currentTarget) return;
    e.preventDefault();
    onOpen();
  };
  return (
    <div className="brief-ticket editable" role="button" tabIndex={0} title="Click to edit the ticket" onClick={click} onKeyDown={key}>
      {children}
    </div>
  );
}

// The brief as markdown in a box, with Save, which sends it to the triager (`edit_queue_brief`), and Cancel; Escape
// cancels and Cmd or Ctrl with Enter saves. Both are disabled while a command runs on the item.
function TicketEditor({ item, draft, setDraft, call, busy }: { item: QueueItem; draft: string; setDraft: (d: string | null) => void; call: QueueCall; busy: boolean }) {
  const empty = !draft.trim();
  const save = async () => {
    if (empty || busy) return;
    if (await call("edit_queue_brief", { id: item.id, brief: draft })) setDraft(null);
  };
  const key = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      setDraft(null);
    } else if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && !e.nativeEvent.isComposing) {
      e.preventDefault();
      save();
    }
  };
  return (
    <div className="brief-change brief-ticket-edit">
      <DictatedTextarea aria-label="Ticket" value={draft} autoFocus readOnly={busy} onValue={setDraft} onKeyDown={key} />
      <div className="brief-actions">
        <button className="primary" disabled={busy || empty} onClick={save}>
          Save
        </button>
        <button disabled={busy} onClick={() => setDraft(null)}>
          Cancel
        </button>
      </div>
    </div>
  );
}
