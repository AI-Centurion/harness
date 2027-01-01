import { useState } from "react";
import { invoke } from "../transport";

// What was typed in each conversation and not sent, kept while the window is open.
const unsent = new Map<number, string>();

// The reply box. Claude's draft replaces what is typed, which it takes as what the user wants to say; only Send sends.
export function ReplyBox({ conversation, onSent }: { conversation: number; onSent: () => void }) {
  const [text, setText] = useState(unsent.get(conversation) ?? "");
  const [beforeDraft, setBeforeDraft] = useState<string | null>(null);
  const [busy, setBusy] = useState<"sending" | "drafting" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const change = (t: string) => {
    unsent.set(conversation, t);
    setText(t);
  };
  const run = (what: "sending" | "drafting", work: Promise<void>) => {
    setBusy(what);
    setError(null);
    work.catch((e) => setError(String(e))).finally(() => setBusy(null));
  };
  const send = () => {
    if (!text.trim() || busy) return;
    run(
      "sending",
      invoke("send_inbox_message", { conversation, text: text.trim() }).then(() => {
        change("");
        setBeforeDraft(null);
        onSent();
      }),
    );
  };
  const draft = () =>
    run(
      "drafting",
      invoke<string>("draft_inbox_reply", { conversation, guidance: text.trim() }).then((d) => {
        setBeforeDraft(text);
        change(d);
      }),
    );
  return (
    <div className="inbox-reply">
      {error && <p className="error">{error}</p>}
      <textarea
        autoFocus
        rows={Math.min(8, Math.max(2, text.split("\n").length))}
        placeholder="Write a reply, or a few words for Claude to draft from"
        aria-label="Reply"
        value={text}
        readOnly={busy !== null}
        onChange={(e) => change(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== "Enter" || e.shiftKey || e.nativeEvent.isComposing) return;
          e.preventDefault();
          send();
        }}
      />
      <div>
        <button disabled={busy !== null} onClick={draft}>
          {busy === "drafting" ? "Drafting…" : "Draft with Claude"}
        </button>
        {beforeDraft !== null && !busy && <button onClick={() => (change(beforeDraft), setBeforeDraft(null))}>Undo draft</button>}
        <button className="primary" disabled={!text.trim() || busy !== null} onClick={send}>
          {busy === "sending" ? "Sending…" : "Send"}
        </button>
      </div>
    </div>
  );
}
