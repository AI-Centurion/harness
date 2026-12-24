import { type FormEvent, useState } from "react";
import { invoke } from "../transport";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// Takes the id and private key file of an App that already exists, folded away until opened.
export function ExistingGitHubAppForm({ onSaved }: { onSaved: (appId: string) => void }) {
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
    <details className="existing-github-app">
      <summary>Enter an existing app</summary>
      <form onSubmit={save}>
        <label>
          App ID
          <input autoComplete="off" spellCheck={false} value={appId} onChange={(e) => setAppId(e.target.value)} />
        </label>
        <label>
          Private key file (.pem)
          <input type="file" accept=".pem" onChange={(e) => setKeyFile(e.target.files?.[0] ?? null)} />
        </label>
        {error && <p className="error">{error}</p>}
        <div className="settings-row">
          <button className="primary" disabled={!appId.trim() || !keyFile}>
            Save
          </button>
          <HelpTip about="GitHub App" links={[HELP_LINKS.githubApp]}>
            The App needs read and write access to Contents and Pull requests and read access to Actions and Checks, and must be installed
            on the repository. Harness keeps the key in this Mac's Keychain.
          </HelpTip>
        </div>
      </form>
    </details>
  );
}
