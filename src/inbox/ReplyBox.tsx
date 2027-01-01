import { useState } from "react";
import { invoke } from "../transport";

// What was typed in each conversation and not sent, kept while the window is open.
const unsent = new Map<number, string>();

// The reply box. Only Send, or Enter, sends.
export function ReplyBox({ conversation, onSent }: { conversation: number; onSent: () => void }) {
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
      await invoke("send_inbox_message", { conversation, text: text.trim() });
      change("");
      onSent();
    } catch (e) {
      setError(String(e));
    } finally {
      setSending(false);
    }
  }
  return (
    <div className="inbox-reply">
      {error && <p className="error">{error}</p>}
      <textarea
        rows={Math.min(8, Math.max(2, text.split("\n").length))}
        placeholder="Write a reply"
        aria-label="Reply"
        value={text}
        readOnly={sending}
        onChange={(e) => change(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== "Enter" || e.shiftKey || e.nativeEvent.isComposing) return;
          e.preventDefault();
          void send();
        }}
      />
      <div>
        <button data-primary disabled={!text.trim() || sending} onClick={() => void send()}>
          {sending ? "Sending…" : "Send"}
        </button>
      </div>
    </div>
  );
}
