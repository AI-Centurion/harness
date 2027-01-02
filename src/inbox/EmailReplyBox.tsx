import { type ReactNode, useState } from "react";
import { isMac } from "../app/Sidebar";
import { invoke } from "../transport";
import { ReplyField, SendButton } from "./ReplyField";
import { type Message, personName } from "./types";
import { useReply } from "./useReply";

// The reply box of an email thread, answering its newest email: to everyone on it, or to its sender only. Only Send,
// or ⌘↩, sends. `children` go before Send.
export function EmailReplyBox({ newest, conversation, onSent, children }: { newest: Message; conversation: number; onSent: () => void; children: ReactNode }) {
  const [senderOnly, setSenderOnly] = useState(false);
  const reply = useReply(conversation, (text) => invoke("send_email_reply", { message: newest.id, text, senderOnly }), onSent);
  const { reply_to, reply_all_cc } = newest.email!;
  const sender = reply_to.map(personName).join(", ");
  return (
    <div className="inbox-reply">
      {reply.error && <p className="error">{reply.error}</p>}
      <div className="email-to">
        <span>To {[...reply_to, ...(senderOnly ? [] : reply_all_cc)].map(personName).join(", ")}</span>
        {reply_all_cc.length > 0 && (
          <select aria-label="Who the reply goes to" value={senderOnly ? "sender" : "all"} disabled={reply.sending} onChange={(e) => setSenderOnly(e.target.value === "sender")}>
            <option value="all">Reply to all</option>
            <option value="sender">Reply to {sender} only</option>
          </select>
        )}
      </div>
      <ReplyField reply={reply} rows={3} maxRows={12} isSendKey={(e) => e.metaKey || e.ctrlKey} />
      <div className="email-send">
        {children}
        {isMac && (
          <span className="muted" aria-hidden="true">
            ⌘↩
          </span>
        )}
        <SendButton reply={reply} />
      </div>
    </div>
  );
}
