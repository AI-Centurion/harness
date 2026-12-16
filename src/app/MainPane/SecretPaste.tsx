import { type FormEvent, useEffect, useRef, useState } from "react";
import { invoke } from "../../transport";
import { type SecretRequest } from "./SecretDialog";

export function SecretPaste({ request, onDone }: { request: SecretRequest; onDone: (sent: boolean) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const value = useRef<HTMLInputElement>(null);
  const sent = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current?.showModal(), []);
  async function save(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await invoke("save_secret", { id: request.id, value: value.current?.value ?? "" });
      sent.current = true;
      dialog.current?.close();
    } catch (err) {
      setError(String(err));
    }
    if (value.current) value.current.value = "";
    setBusy(false);
  }
  return (
    <dialog
      ref={dialog}
      className="connect"
      aria-labelledby="secret-title"
      onClose={() => {
        if (!sent.current) invoke("cancel_secret", { id: request.id }).catch(() => {});
        onDone(sent.current);
      }}
    >
      <h2 id="secret-title">An agent needs a secret: {request.name}</h2>
      <p>{request.reason}</p>
      <p className="muted">
        Harness saves it to a file on the Mac that only your user can read, gives the agent only the file's path, and
        deletes the file within 10 minutes. It never appears in the chat.
      </p>
      <form className="settings-row accounts-form" onSubmit={save}>
        <input ref={value} type="password" aria-label="Secret" placeholder="Paste the secret" autoComplete="off" spellCheck={false} autoFocus />
        <button className="close" type="submit" disabled={busy} data-primary>
          Save
        </button>
        <button type="button" className="close" disabled={busy} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
      </form>
      {error && <p className="error">{error}</p>}
    </dialog>
  );
}
