import { useState } from "react";
import { invoke } from "../../transport";
import { ConfirmRow } from "../window/ConfirmRow";
import { SettingsRow } from "../window/SettingsRow";

// The id of the GitHub App in use. Remove asks first: the Keychain holds the only copy of the App's key.
export function GitHubAppRow({ appId, removed, setError }: { appId: string; removed: () => void; setError: (e: string | null) => void }) {
  const [asking, setAsking] = useState(false);

  async function remove() {
    setError(null);
    try {
      await invoke("remove_github_app");
      removed();
    } catch (e) {
      setError(String(e));
      setAsking(false);
    }
  }

  if (asking)
    return <ConfirmRow question="Remove the GitHub App and delete its key from the Keychain?" action="Remove" onYes={remove} onCancel={() => setAsking(false)} />;
  return (
    <SettingsRow icon="app" name="GitHub App">
      <span className="muted">{appId}</span>
      <button className="close" aria-label="Remove the GitHub App" onClick={() => setAsking(true)}>
        Remove
      </button>
    </SettingsRow>
  );
}
