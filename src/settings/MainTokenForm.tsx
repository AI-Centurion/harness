import { type FormEvent, useRef, useState } from "react";
import { invoke } from "../transport";
import { SessionTerminal } from "../terminal";
import { openLink } from "../util";

// Gets the main Claude account's token for tasks on GitHub, on the setup page and in Settings → Remote work: runs
// `claude setup-token` in a terminal and takes the token it prints in a field, from which it goes to the Keychain
// without being kept in React state. `cancelLabel` names the button that leaves without a token.
export function MainTokenForm({ cancelLabel, onSaved, onCancel }: { cancelLabel: string; onSaved: () => void; onCancel: () => void }) {
  const token = useRef<HTMLInputElement>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [ended, setEnded] = useState(false);
  // A new run number starts `claude setup-token` again.
  const [run, setRun] = useState(0);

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
    <div className="main-token">
      <ol>
        <li>Your browser opens. Approve access with the account signed in on this Mac.</li>
        <li>Copy the token that appears in the terminal below, and paste it here.</li>
      </ol>
      <form className="settings-row accounts-form" onSubmit={save}>
        <input ref={token} type="password" aria-label="Main login's token" placeholder="Token" autoComplete="off" spellCheck={false} />
        <button className="close" type="submit" disabled={saving}>
          Save token
        </button>
        <button className="close" type="button" onClick={onCancel}>
          {cancelLabel}
        </button>
      </form>
      {error && <p className="error">{error}</p>}
      {ended && (
        <p className="setup-ended">
          <code>claude setup-token</code> has ended. If it printed no token, start it again.{" "}
          <button type="button" onClick={() => (setEnded(false), setRun((r) => r + 1))}>
            Start it again
          </button>
        </p>
      )}
      <SessionTerminal key={run} setup="claude-token" shown onLink={openLink} onExit={() => setEnded(true)} />
    </div>
  );
}
