import { useEffect, useId, useRef, useState, type ReactNode } from "react";

// A dialog of values: loads its values, lets `children` edit them, and saves them on Save or
// Cmd/Ctrl+Enter. `children` gets null while loading.
export function SettingsForm<T>({
  title,
  load,
  save,
  onClose,
  children,
  actions,
}: {
  title: string;
  load: () => Promise<T>;
  save: (values: T) => Promise<unknown>;
  onClose: () => void;
  children: (values: T | null, set: (values: T) => void) => ReactNode;
  // Extra controls at the start of the Cancel/Save row.
  actions?: (values: T | null, set: (values: T) => void) => ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  // Unique, so the app Settings opened over a project's settings (Cmd+,) has its own title.
  const titleId = useId();
  const [values, setValues] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Focus goes back here on close; done by hand because xterm's hidden textarea may not get it back.
  // Read during the first render, so StrictMode's second effect run cannot replace it.
  const [before] = useState(() => document.activeElement as HTMLElement | null);

  useEffect(() => {
    dialog.current?.showModal();
    load().then(setValues, (e) => setError(String(e)));
    return () => before?.focus();
  }, [before]);

  async function submit() {
    if (!values || saving) return;
    setSaving(true);
    setError(null);
    try {
      await save(values);
      dialog.current?.close();
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="connect settings"
      aria-labelledby={titleId}
      onClose={onClose}
      // Escape would close the dialog before the save finishes.
      onCancel={(e) => saving && e.preventDefault()}
    >
      <h2 id={titleId}>{title}</h2>
      {children(values, setValues)}
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        {actions?.(values, setValues)}
        <button className="close" disabled={saving} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button className="close" disabled={!values || saving} data-primary onClick={submit}>
          {saving ? "Saving…" : "Save"}
        </button>
      </div>
    </dialog>
  );
}
