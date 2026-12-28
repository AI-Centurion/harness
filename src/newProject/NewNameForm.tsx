import { useState } from "react";

// A small form that names something new, a repository or a folder, and creates it with `onCreate`, which gives an
// error or null. It closes itself once that works.
export function NewNameForm({ label, placeholder, onCreate, onClose }: { label: string; placeholder: string; onCreate: (name: string) => Promise<string | null>; onClose: () => void }) {
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function submit() {
    if (!name.trim() || busy) return;
    setBusy(true);
    const e = await onCreate(name.trim());
    setBusy(false);
    if (e) setError(e);
    else onClose();
  }
  return (
    <form className="new-name" onSubmit={(e) => (e.preventDefault(), void submit())}>
      <input aria-label={label} placeholder={placeholder} value={name} disabled={busy} autoFocus onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Escape" && onClose()} />
      <button type="submit" disabled={!name.trim() || busy}>
        {busy ? "Creating…" : "Create"}
      </button>
      <button type="button" onClick={onClose} disabled={busy}>
        Cancel
      </button>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}
