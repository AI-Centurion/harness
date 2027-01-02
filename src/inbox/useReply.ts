import { useState } from "react";
import { type Attachments } from "./useAttachments";

// What was typed in each conversation and not sent, kept while the window is open.
const unsent = new Map<number, string>();

// The reply being written in `conversation`, with the photos and files in `attachments` when it can carry them. Send
// sends each file as a message of its own, one at a time, then the text with `post`. Each file leaves the reply once
// sent; on an error sending stops, and what was not sent stays, with the `error`, so trying again sends nothing twice.
export function useReply(conversation: number, post: (text: string) => Promise<unknown>, onSent: () => void, attachments?: Attachments) {
  const [text, setText] = useState(unsent.get(conversation) ?? "");
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const files = attachments?.sendable ?? [];
  const canSend = !!text.trim() || files.length > 0;
  const change = (t: string) => {
    unsent.set(conversation, t);
    setText(t);
  };
  async function send() {
    if (!canSend || sending) return;
    setSending(true);
    setError(null);
    let sentAny = false;
    try {
      for (const file of files) {
        await attachments!.send(file);
        sentAny = true;
      }
      if (text.trim()) {
        await post(text.trim());
        change("");
        sentAny = true;
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setSending(false);
      if (sentAny) onSent();
    }
  }
  return { text, change, send, canSend, sending, error };
}
export type Reply = ReturnType<typeof useReply>;
