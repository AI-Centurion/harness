import { invoke } from "../transport";
import { ReplyField, SendButton } from "./ReplyField";
import { useReply } from "./useReply";

// The reply box of a chat. Only Send, or Enter, sends.
export function ReplyBox({ conversation, onSent }: { conversation: number; onSent: () => void }) {
  const reply = useReply(conversation, (text) => invoke("send_inbox_message", { conversation, text }), onSent);
  return (
    <div className="inbox-reply">
      {reply.error && <p className="error">{reply.error}</p>}
      <ReplyField reply={reply} rows={2} maxRows={8} isSendKey={(e) => !e.shiftKey} />
      <div>
        <SendButton reply={reply} />
      </div>
    </div>
  );
}
