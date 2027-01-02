import { type ClipboardEvent, type DragEvent, useState } from "react";
import { invoke } from "../transport";
import { AttachButton, AttachmentTiles } from "./AttachmentTiles";
import { ReplyField, SendButton } from "./ReplyField";
import { useAttachments } from "./useAttachments";
import { useReply } from "./useReply";

// The services whose chats Harness can send photos and files in.
const SENDS_FILES = ["google_messages"];

// The reply box of a chat. Only Send, or Enter, sends. In a chat of a service that sends files, the paperclip, a pasted
// photo or a file dropped on the box attaches them.
export function ReplyBox({ conversation, service, onSent }: { conversation: number; service: string; onSent: () => void }) {
  const attachments = useAttachments(conversation);
  const canAttach = SENDS_FILES.includes(service);
  const reply = useReply(conversation, (text) => invoke("send_inbox_message", { conversation, text }), onSent, canAttach ? attachments : undefined);
  const [dropping, setDropping] = useState(false);
  const carriesFiles = (e: DragEvent) => canAttach && e.dataTransfer.types.includes("Files");
  // Photos pasted from the clipboard; text pastes as usual.
  const onPaste = (e: ClipboardEvent) => {
    const photos = [...e.clipboardData.files].filter((f) => f.type.startsWith("image/"));
    if (!photos.length || reply.sending) return;
    e.preventDefault();
    void attachments.add(photos);
  };
  return (
    <div
      className={dropping ? "inbox-reply dropping" : "inbox-reply"}
      onDragOver={(e) => {
        if (!carriesFiles(e)) return;
        e.preventDefault();
        setDropping(!reply.sending);
      }}
      onDragLeave={(e) => e.currentTarget.contains(e.relatedTarget as Node | null) || setDropping(false)}
      onDrop={(e) => {
        if (!carriesFiles(e)) return;
        e.preventDefault();
        setDropping(false);
        if (!reply.sending) void attachments.add([...e.dataTransfer.files]);
      }}
    >
      {dropping && <div className="attachment-drop">Drop to attach</div>}
      {reply.error && <p className="error">{reply.error}</p>}
      {canAttach && <AttachmentTiles state={attachments} sending={reply.sending} />}
      <ReplyField reply={reply} rows={2} maxRows={8} isSendKey={(e) => !e.shiftKey} onPaste={canAttach ? onPaste : undefined} />
      <div>
        {canAttach && <AttachButton state={attachments} disabled={reply.sending} />}
        <SendButton reply={reply} />
      </div>
    </div>
  );
}
