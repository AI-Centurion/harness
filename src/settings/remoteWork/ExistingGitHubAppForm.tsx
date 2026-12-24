import { type FormEvent, useState } from "react";
import { invoke } from "../../transport";
import { SettingsCardBody } from "../window/SettingsCard";
import { SettingsField } from "../window/SettingsField";

// Takes the id and private key file of a GitHub App that already exists.
export function ExistingGitHubAppForm({ onSaved, onCancel }: { onSaved: (appId: string) => void; onCancel: () => void }) {
  const [appId, setAppId] = useState("");
  const [keyFile, setKeyFile] = useState<File | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function save(e: FormEvent) {
    e.preventDefault();
    setError(null);
    try {
      await invoke("save_github_app", { appId: appId.trim(), privateKey: await keyFile!.text() });
      onSaved(appId.trim());
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <SettingsCardBody>
      <form onSubmit={save}>
        <SettingsField label="App ID">
          <input autoComplete="off" spellCheck={false} value={appId} onChange={(e) => setAppId(e.target.value)} />
        </SettingsField>
        <SettingsField label="Private key (.pem)">
          <input type="file" accept=".pem" onChange={(e) => setKeyFile(e.target.files?.[0] ?? null)} />
        </SettingsField>
        <p className="settings-note">The App must be installed on the repository.</p>
        {error && <p className="error">{error}</p>}
        <div className="settings-buttons">
          <button type="button" className="close" onClick={onCancel}>
            Cancel
          </button>
          <button className="close" data-primary disabled={!appId.trim() || !keyFile}>
            Save
          </button>
        </div>
      </form>
    </SettingsCardBody>
  );
}
