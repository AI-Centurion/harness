import { useEffect, useId, useState } from "react";
import { HelpTip } from "../../HelpTip";
import { HELP_LINKS } from "../../helpLinks";
import { invoke } from "../../transport";
import { SettingsRow } from "../window/SettingsRow";
import { ExistingGitHubAppForm } from "./ExistingGitHubAppForm";

// A repository of a project: `owner/name` and the folder it is in. One that is in two projects is listed for each.
type ProjectRepository = { project_id: string; project_name: string; name: string; folder: string };

// Has GitHub create an App for the chosen repository in the browser, or takes one that already exists.
export function SetUpGitHubApp({ setAppId, setError }: { setAppId: (id: string | null) => void; setError: (e: string | null) => void }) {
  const [repositories, setRepositories] = useState<ProjectRepository[]>();
  const [chosen, setChosen] = useState(0);
  const [waiting, setWaiting] = useState(false);
  const [existing, setExisting] = useState(false);
  const repositoryId = useId();
  useEffect(() => void invoke<ProjectRepository[]>("project_repositories").then(setRepositories, (e) => setError(String(e))), []);
  const repository = repositories?.[chosen];

  async function setUp() {
    setError(null);
    setWaiting(true);
    try {
      setAppId(await invoke<string>("create_github_app", { folder: repository?.folder }));
    } catch (e) {
      setError(String(e));
      // The App can be saved although a later step failed.
      await invoke<string | null>("github_app_id").then(setAppId, () => {});
    }
    setWaiting(false);
  }

  return (
    <>
      <SettingsRow icon="repository" name="Repository" htmlFor={repository && repositoryId}>
        {repository ? (
          <select id={repositoryId} value={chosen} disabled={waiting} onChange={(e) => setChosen(Number(e.target.value))}>
            {repositories.map((r, i) => (
              <option key={i} value={i}>
                {r.name} ({r.project_name})
              </option>
            ))}
          </select>
        ) : (
          repositories && <span className="settings-hint">None of your projects has a repository on GitHub yet</span>
        )}
      </SettingsRow>
      <SettingsRow
        icon="app"
        name={waiting ? "Create the App on GitHub's page in your browser" : "GitHub App"}
        help={
          <HelpTip about="GitHub App" links={[HELP_LINKS.githubApp]}>
            <p>
              Harness opens GitHub in your browser with a private App filled in: read and write access to Contents and Pull requests, read access to
              Actions and Checks. Create it, then install it on the repository. Its key stays in this Mac's Keychain.
            </p>
            <p>
              The App belongs to the repository's owner and installs only on that account. For an organisation's repository, you must be allowed to
              create Apps there.
            </p>
          </HelpTip>
        }
      >
        {waiting ? (
          <button className="close" onClick={() => void invoke("cancel_github_app_creation")}>
            Cancel
          </button>
        ) : (
          <>
            <button className="close" aria-expanded={existing} onClick={() => setExisting(!existing)}>
              Use existing
            </button>
            <button className="close" data-primary disabled={!repository} onClick={setUp}>
              Set up GitHub
            </button>
          </>
        )}
      </SettingsRow>
      {existing && !waiting && <ExistingGitHubAppForm onSaved={setAppId} onCancel={() => setExisting(false)} />}
    </>
  );
}
