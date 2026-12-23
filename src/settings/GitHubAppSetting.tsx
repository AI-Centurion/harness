import { type FormEvent, useEffect, useState } from "react";
import { invoke } from "../transport";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// The GitHub App that tasks running on GitHub get their repository access from: its id and private key file, or the
// id it is set up with and Remove. Part of the Remote connection tab, so shown on the Mac only.
export function GitHubAppSetting() {
  const [appId, setAppId] = useState<string | null>();
  const [error, setError] = useState<string | null>(null);

  useEffect(() => void invoke<string | null>("github_app_id").then(setAppId, (e) => setError(String(e))), []);

  async function remove() {
    setError(null);
    try {
      await invoke("remove_github_app");
      setAppId(null);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <section>
      <h3>Tasks on GitHub</h3>
      {appId && (
        <div className="settings-row">
          <span>
            Using GitHub App <strong>{appId}</strong>
          </span>
          <button className="close" onClick={remove}>
            Remove
          </button>
        </div>
      )}
      {appId === null && <ConnectForm onSaved={setAppId} />}
      {error && <p className="error">{error}</p>}
    </section>
  );
}

function ConnectForm({ onSaved }: { onSaved: (appId: string) => void }) {
  const [appId, setAppId] = useState("");
  const [keyFile, setKeyFile] = useState<File | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function connect(e: FormEvent) {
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
    <form onSubmit={connect}>
      <p className="muted">A task can run on a GitHub Actions runner instead of this Mac. Its access to the repository comes from a GitHub App of yours.</p>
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
          Create an App with read and write access to Contents and Pull requests and read access to Actions and Checks,
          install it on the repository, and download a private key. Harness keeps the key in this Mac's Keychain.
        </HelpTip>
      </div>
    </form>
  );
}
