import { useEffect, useRef, useState } from "react";
import { DictatedTextarea } from "../dictation";
import { MODELS, useDraft } from "../util";
import { AddImageButton, ImageField, useImages } from "../images";
import { isMac } from "../app/Sidebar";
import { TALK_HINT } from "./labels";

// The keys that open the dialog, as App.tsx binds them.
function shortcut(talk: boolean) {
  if (isMac) return talk ? "⇧⌘N" : "⌘N";
  return talk ? "Ctrl+Shift+N" : "Ctrl+N";
}

// Adds an item at the bottom of a project's queue, where a triager then writes its brief; with talk, starts a
// chat instead.
// `subject` (with talk): what the chat is about, shown under the heading, as "#600 feat: pulse red…"; `draft` names where
// the unsent text and images are saved, one per subject.
export function NewItemDialog({ project, name, talk, subject, draft, error, onAdd, onClose }: { project: string; name: string; talk?: boolean; subject?: string; draft?: string; error: string | null; onAdd: (text: string, images: string[], model?: string) => Promise<boolean>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const key = draft ?? (talk ? "talk" : "item");
  const [text, setText] = useDraft(project, key);
  const [sending, setSending] = useState(false);
  // A conversation starts on Opus unless another model is picked.
  const [model, setModel] = useState("opus");
  const pictures = useImages(box, project, key);
  const canAdd = (!!text.trim() || pictures.ready) && !pictures.uploading && !sending;
  useEffect(() => dialog.current?.showModal(), []);

  async function add() {
    if (!canAdd) return;
    setSending(true);
    if (await onAdd(text.trim(), pictures.images.flatMap((i) => (i.path ? [i.path] : [])), talk ? model : undefined)) (setText(""), pictures.clear(), dialog.current?.close());
    else setSending(false);
  }

  return (
    <dialog
      ref={dialog}
      className="connect settings request ask new-item"
      aria-labelledby="new-item-title"
      onClose={(e) => e.target === e.currentTarget && onClose()}
    >
      <h2 id="new-item-title">{talk ? "New chat" : "New item"} for {name}{!subject && <span className="shortcut-hint" aria-hidden="true">{shortcut(!!talk)}</span>}</h2>
      {subject && <p className="chat-subject">{subject}</p>}
      <p className="muted">{talk ? `${TALK_HINT} It works in ${name}.` : `Added to the bottom of the queue of ${name}. Harness then reads a little of the code and writes a ticket for it.`}</p>
      <ImageField state={pictures} disabled={sending} />
      <DictatedTextarea
        box={box}
        aria-labelledby="new-item-title"
        placeholder={talk ? "What do you want to ask, or get done?" : "What should be done?"}
        value={text}
        readOnly={sending}
        autoFocus
        onValue={setText}
        onPaste={pictures.onPaste}
      />
      <div className="add-image-row">
        <AddImageButton state={pictures} disabled={sending} />
        {talk && (
          <div className="model-toggle" role="radiogroup" aria-label="Model">
            {MODELS.map((m) => (
              <button key={m} type="button" role="radio" aria-checked={model === m} disabled={sending} onClick={() => setModel(m)}>
                {m[0].toUpperCase() + m.slice(1)}
              </button>
            ))}
          </div>
        )}
      </div>
      {error && !sending && (
        <p className="error" role="alert">
          Not added: {error} Your text is kept.
        </p>
      )}
      <div className="settings-row settings-actions">
        <button className="close" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button className="close" disabled={!canAdd} data-primary onClick={add}>
          {sending ? (talk ? "Starting…" : "Adding…") : pictures.uploading ? "Uploading…" : talk ? "Start" : "Add"}
        </button>
      </div>
    </dialog>
  );
}
