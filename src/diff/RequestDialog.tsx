import { useEffect, useRef, useState } from "react";
import { DictatedTextarea } from "../dictation";
import { useDraft } from "../util";
import { showDialog } from "../follow/showDialog";

// Asks what should change and hands it to `onSend`; `note` says where it goes.
export function RequestDialog({
  project,
  draft,
  label,
  note,
  onSend,
  onSent,
  onClose,
}: {
  // Where the unsent text is saved: one per pull request or file of the project.
  project: string;
  draft: string;
  label: string;
  note: string;
  onSend: (instruction: string) => Promise<unknown>;
  onSent: () => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [text, setText] = useDraft(project, draft);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const instruction = text.trim();

  // showModal focuses the textarea, the first control.
  useEffect(() => showDialog(dialog.current), []);

  async function send() {
    if (!instruction || sending) return;
    setSending(true);
    try {
      await onSend(instruction);
      setText("");
      onSent();
      dialog.current?.close();
    } catch (e) {
      setError(String(e));
      setSending(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="connect settings request"
      aria-labelledby="request-title"
      onClose={onClose}
    >
      <h2 id="request-title">{label}</h2>
      <p className="muted">{note}</p>
      <DictatedTextarea aria-labelledby="request-title" value={text} readOnly={sending} onValue={setText} />
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button className="close" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button className="close" disabled={!instruction || sending} data-primary onClick={send}>
          {sending ? "Sending…" : "Send"}
        </button>
      </div>
    </dialog>
  );
}
