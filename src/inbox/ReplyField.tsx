import { type ClipboardEvent, type KeyboardEvent } from "react";
import { type Reply } from "./useReply";

// The box a reply is written in, which grows to `maxRows`. `isSendKey`: whether the Enter pressed sends it. `onPaste`
// may take a paste for itself; text it leaves pastes as usual.
export function ReplyField({ reply, rows, maxRows, isSendKey, onPaste }: { reply: Reply; rows: number; maxRows: number; isSendKey: (e: KeyboardEvent) => boolean; onPaste?: (e: ClipboardEvent) => void }) {
  return (
    <textarea
      rows={Math.min(maxRows, Math.max(rows, reply.text.split("\n").length))}
      placeholder="Write a reply"
      aria-label="Reply"
      value={reply.text}
      readOnly={reply.sending}
      onChange={(e) => reply.change(e.target.value)}
      onPaste={onPaste}
      onKeyDown={(e) => {
        if (e.key !== "Enter" || e.nativeEvent.isComposing || !isSendKey(e)) return;
        e.preventDefault();
        void reply.send();
      }}
    />
  );
}

// Off while there is nothing to send: no text, and no attachment that can be sent.
export function SendButton({ reply }: { reply: Reply }) {
  return (
    <button data-primary disabled={!reply.canSend || reply.sending} onClick={() => void reply.send()}>
      {reply.sending ? "Sending…" : "Send"}
    </button>
  );
}
