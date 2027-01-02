import { useState } from "react";

// What was typed in each conversation and not sent, kept while the window is open.
const unsent = new Map<number, string>();

// The reply being written in `conversation`. `post` sends it; a reply that could not be sent stays, with the `error`.
export function useReply(conversation: number, post: (text: string) => Promise<unknown>, onSent: () => void) {
  const [text, setText] = useState(unsent.get(conversation) ?? "");
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const change = (t: string) => {
    unsent.set(conversation, t);
    setText(t);
  };
  async function send() {
    if (!text.trim() || sending) return;
    setSending(true);
    setError(null);
    try {
      await post(text.trim());
      change("");
      onSent();
    } catch (e) {
      setError(String(e));
    } finally {
      setSending(false);
    }
  }
  return { text, change, send, sending, error };
}
export type Reply = ReturnType<typeof useReply>;
