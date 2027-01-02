import { type FormEvent, useEffect, useRef, useState } from "react";
import { invoke } from "../../transport";
import { SettingsCardBody } from "../window/SettingsCard";
import { SettingsField } from "../window/SettingsField";

type ApiCredentials = { api_id: string | null; api_hash_saved: boolean };

// The API ID and API hash from my.telegram.org, on the Mac only. The hash goes from the field to the Keychain without
// being kept in React state; once saved, an empty field keeps it.
export function TelegramApiCredentials() {
  const [saved, setSaved] = useState<ApiCredentials | null>(null);
  const [apiId, setApiId] = useState("");
  const apiHash = useRef<HTMLInputElement>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = () =>
    invoke<ApiCredentials>("telegram_api_credentials").then((c) => {
      setSaved(c);
      setApiId(c.api_id ?? "");
    }, (e) => setError(String(e)));
  useEffect(() => void load(), []);

  async function save(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await invoke("save_telegram_api_credentials", { apiId, apiHash: apiHash.current!.value });
      apiHash.current!.value = "";
      await load();
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  return (
    <SettingsCardBody>
      <form onSubmit={save}>
        <SettingsField label="API ID">
          <input inputMode="numeric" autoComplete="off" spellCheck={false} value={apiId} onChange={(e) => setApiId(e.target.value)} />
        </SettingsField>
        <SettingsField label="API hash">
          <input ref={apiHash} type="password" autoComplete="off" spellCheck={false} placeholder={saved?.api_hash_saved ? "Saved" : undefined} />
        </SettingsField>
        {error && <p className="error">{error}</p>}
        <div className="settings-buttons">
          <button className="close" disabled={saving || saved === null}>
            {saving ? "Saving…" : "Save"}
          </button>
        </div>
      </form>
    </SettingsCardBody>
  );
}
