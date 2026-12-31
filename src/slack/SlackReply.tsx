import { type FormEvent, useRef, useState } from "react";
import { AddImageButton, ImageField, useImages } from "../images";
import { MessageField } from "../chat/MessageField";
import { invoke } from "../transport";
import { channelName } from "./channelName";
import { type SlackThread } from "./types";
import { useFocusedRefresh } from "./useFocusedRefresh";

// The reply box of a Slack tab: text and pasted, dropped or picked images, posted as the user where the tab's replies
// go (the thread, or the channel or direct message). Nothing is posted until the user presses Send; once posted,
// `onSent` reads the tab's messages again so the reply shows at once. While the box has focus, the tab is read from
// Slack every few seconds rather than at the back end's poll.
export function SlackReply({ thread, onSent }: { thread: SlackThread; onSent?: () => void }) {
  const field = useRef<HTMLTextAreaElement>(null);
  const pictures = useImages(field);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [focused, setFocused] = useState(false);
  useFocusedRefresh(thread.id, focused);
  async function send(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await invoke("slack_post_reply", { id: thread.id, text, images: pictures.images.flatMap((i) => (i.path ? [i.path] : [])) });
      setText("");
      pictures.clear();
      onSent?.();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }
  const placeholder = thread.reply_to !== "channel" ? "Reply in the thread" : thread.direct ? `Reply to ${channelName(thread)}` : `Reply in ${channelName(thread)}`;
  return (
    <>
      <form className="chat-send slack-reply" onSubmit={send} onDragOver={(e) => e.preventDefault()} onDrop={pictures.onDrop}>
        <ImageField state={pictures} disabled={busy} />
        <AddImageButton state={pictures} disabled={busy} />
        <MessageField
          field={field}
          aria-label="Reply"
          placeholder={placeholder}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onPaste={pictures.onPaste}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
        />
        <SendButton busy={busy} text={text} pictures={pictures} />
      </form>
      {error && (
        <p className="error slack-reply-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}

// Send, held back while the reply is being sent, while an image is still uploading, or while there is nothing to send.
function SendButton({ busy, text, pictures }: { busy: boolean; text: string; pictures: ReturnType<typeof useImages> }) {
  const empty = !text.trim() && !pictures.ready;
  return <button disabled={busy || empty || pictures.uploading}>{pictures.uploading ? "Uploading…" : busy ? "Sending…" : "Send"}</button>;
}
