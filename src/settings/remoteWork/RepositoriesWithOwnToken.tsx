import { useEffect, useState } from "react";
import { HelpTip } from "../../HelpTip";
import { invoke } from "../../transport";
import { SettingsRow } from "../window/SettingsRow";

// The repositories whose Claude token someone else saved. Their runs keep it, whatever account is chosen, until the
// user lets Harness replace it.
export function RepositoriesWithOwnToken({ setError }: { setError: (e: string | null) => void }) {
  const [repositories, setRepositories] = useState<string[]>([]);
  useEffect(() => void invoke<string[]>("repositories_with_own_claude_token").then(setRepositories, (e) => setError(String(e))), []);

  async function replace(repository: string) {
    setError(null);
    try {
      await invoke("replace_repository_claude_token", { repository });
      setRepositories((all) => all.filter((r) => r !== repository));
    } catch (e) {
      setError(String(e));
    }
  }

  return repositories.map((repository) => (
    <SettingsRow
      key={repository}
      icon="repository"
      name={repository}
      note="Uses its own Claude token"
      help={
        <HelpTip about={`the Claude token of ${repository}`}>
          This repository already had a Claude token that Harness did not save, so its runs keep using that one. Let Harness replace it to use the
          account chosen above. The old token cannot be read back.
        </HelpTip>
      }
    >
      <button className="close" aria-label={`Let Harness replace the Claude token of ${repository}`} onClick={() => replace(repository)}>
        Let Harness replace it
      </button>
    </SettingsRow>
  ));
}
