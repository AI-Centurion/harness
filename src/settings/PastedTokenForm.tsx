import { type FormEvent, useRef, useState } from "react";
import { invoke } from "../transport";

// Saving a main login's token pasted by hand, for when Harness cannot read the one `claude setup-token` prints. The
// token goes from the field to the Keychain without being kept in React state.
export function PastedTokenForm({ onSaved }: { onSaved: () => void }) {
  const token = useRef<HTMLInputElement>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function save(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    setError(null);
    try {
      // A token copied from a narrow terminal holds the line breaks it was wrapped with.
      await invoke("save_main_claude_token", { token: token.current!.value.replace(/\s/g, "") });
      onSaved();
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }

  return (
    <details className="pasted-token">
      <summary>Paste a token instead</summary>
      <form className="settings-row accounts-form" onSubmit={save}>
        <input ref={token} type="password" aria-label="Main login's token" placeholder="Token from claude setup-token" autoComplete="off" spellCheck={false} />
        <button className="close" type="submit" disabled={saving}>
          Save token
        </button>
      </form>
      {error && <p className="error">{error}</p>}
    </details>
  );
}
