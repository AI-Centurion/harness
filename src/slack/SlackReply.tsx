import { type FormEvent, useRef, useState } from "react";
import { AddImageButton, ImageField, useImages } from "../images";
import { invoke } from "../transport";
import { channelName } from "./channelName";
import { type SlackThread } from "./types";

// The reply box of a Slack tab: text and pasted, dropped or picked images, posted as the user where the tab's replies
// go (the thread, or the channel or direct message). Nothing is posted until the user presses Send.
export function SlackReply({ thread }: { thread: SlackThread }) {
  const field = useRef<HTMLInputElement>(null);
  const pictures = useImages(field);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function send(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await invoke("slack_post_reply", {
        id: thread.id,
        text,
        images: pictures.images.flatMap((i) => (i.path ? [i.path] : [])),
      });
      setText("");
      pictures.clear();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }
  const where =
    thread.reply_to === "channel" ? channelName(thread) : "the thread";
  return (
    <>
      <form
        className="chat-send slack-reply"
        onSubmit={send}
        onDragOver={(e) => e.preventDefault()}
        onDrop={pictures.onDrop}
      >
        <ImageField state={pictures} disabled={busy} />
        <AddImageButton state={pictures} disabled={busy} />
        <input
          ref={field}
          aria-label="Reply"
          placeholder={`Reply in ${where}`}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onPaste={pictures.onPaste}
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
function SendButton({
  busy,
  text,
  pictures,
}: {
  busy: boolean;
  text: string;
  pictures: ReturnType<typeof useImages>;
}) {
  const empty = !text.trim() && !pictures.ready;
  return (
    <button disabled={busy || empty || pictures.uploading}>
      {pictures.uploading ? "Uploading…" : busy ? "Sending…" : "Send"}
    </button>
  );
}
