import { useState } from "react";
import { type QueueCall, type QueueItem, useDraft } from "../util";

// What a held item sends to its triager: the note, kept as a draft per item, and whether it is being sent.
export function useRevision(item: QueueItem, call: QueueCall) {
  const [note, setNote] = useDraft(item.project_id, `brief:${item.id}`);
  const [sending, setSending] = useState(false);
  const send = async () => {
    if (!note.trim() || sending) return;
    setSending(true);
    if (await call("revise_queue_item", { id: item.id, note: note.trim() })) setNote("");
    setSending(false);
  };
  return { note, setNote, sending, send };
}
export type Revision = ReturnType<typeof useRevision>;
