import { type FormEvent, useRef, useState } from "react";
import { invoke } from "../../transport";
import { SettingsField } from "../window/SettingsField";

// The account's two-step password, asked for after the QR code is scanned. It goes from the field to the helper without
// being kept in React state. A wrong one shows an error and the field stays, for another try.
export function TelegramPasswordForm({ hint }: { hint?: string | null }) {
  const password = useRef<HTMLInputElement>(null);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setChecking(true);
    setError(null);
    try {
      await invoke("submit_telegram_password", { password: password.current!.value });
    } catch (e) {
      setError(String(e));
      password.current?.select();
    } finally {
      setChecking(false);
    }
  }

  return (
    <form onSubmit={submit}>
      <p>This account has a two-step password.</p>
      <SettingsField label="Password">
        <input ref={password} type="password" autoComplete="off" placeholder={hint ? `Hint: ${hint}` : undefined} autoFocus />
      </SettingsField>
      {error && <p className="error">{error}</p>}
      <div className="settings-buttons">
        <button className="close" data-primary disabled={checking}>
          {checking ? "Checking…" : "Sign in"}
        </button>
      </div>
    </form>
  );
}
