import { useState } from "react";
import { DictatedTextarea } from "../dictation";
import { useDraft } from "../util";

// A box to write a comment in, kept as a draft of `project` under `draftKey` until `onSend` takes it, then cleared
// before `onSent`. While `onSend` fails, the text stays and the error shows.
export function CommentBox({ project, draftKey, onSend, onSent }: { project: string | null; draftKey: string; onSend: (text: string) => Promise<unknown>; onSent?: () => void }) {
  const [text, setText] = useDraft(project, draftKey);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const comment = text.trim();

  async function send() {
    setSending(true);
    setError(null);
    try {
      await onSend(comment);
      setText("");
      onSent?.();
    } catch (e) {
      setError(String(e));
    }
    setSending(false);
  }

  return (
    <div className="comment-box">
      <DictatedTextarea aria-label="Add a comment" placeholder="Add a comment" value={text} readOnly={sending} onValue={setText} />
      {error && <p className="error">{error}</p>}
      <button disabled={!comment || sending} onClick={send}>
        {sending ? "Sending…" : "Comment"}
      </button>
    </div>
  );
}
