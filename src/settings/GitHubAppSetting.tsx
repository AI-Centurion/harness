import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { ClaudeTokenSecret } from "./ClaudeTokenSecret";
import { ExistingGitHubAppForm } from "./ExistingGitHubAppForm";
import { type ProjectRepository, RepositoryChoice } from "./RepositoryChoice";
import { SetUpGitHub } from "./SetUpGitHub";
import { useClaudeTokenSecret } from "./useClaudeTokenSecret";

// The GitHub App that tasks running on GitHub get their repository access from, and the Claude token they sign in with:
// Set up GitHub or the form for an App that exists, and once there is an App, its id with Remove and the token's
// secret. Part of the Remote connection tab, so shown on the Mac only.
export function GitHubAppSetting() {
  const [appId, setAppId] = useState<string | null>();
  const [repositories, setRepositories] = useState<ProjectRepository[]>();
  const [chosenRepository, setChosenRepository] = useState<ProjectRepository>();
  const repository = chosenRepository ?? repositories?.[0];
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const claudeToken = useClaudeTokenSecret(repository);

  useEffect(() => {
    invoke<string | null>("github_app_id").then(setAppId, (e) => setError(String(e)));
    invoke<ProjectRepository[]>("project_repositories").then(setRepositories, (e) => setError(String(e)));
  }, []);

  async function setUp() {
    setError(null);
    setWaiting(true);
    try {
      setAppId(await invoke<string>("create_github_app", { folder: repository?.folder }));
      if (repository?.claude_account) await claudeToken.save(null);
    } catch (e) {
      setError(String(e));
      // The App can be saved although a later step failed.
      await invoke<string | null>("github_app_id").then(setAppId, () => {});
    }
    setWaiting(false);
  }

  async function remove() {
    setError(null);
    try {
      await invoke("remove_github_app");
      setAppId(null);
    } catch (e) {
      setError(String(e));
    }
  }

  function chooseRepository(chosen: ProjectRepository) {
    setChosenRepository(chosen);
    claudeToken.reset();
  }

  const repositoryChoice = repositories && (
    <RepositoryChoice repositories={repositories} chosen={repository} disabled={waiting || claudeToken.saving} choose={chooseRepository} />
  );
  return (
    <section className="github-app-settings">
      <h3>Tasks on GitHub</h3>
      {appId && (
        <>
          <div className="settings-row">
            <span>
              Using GitHub App <strong>{appId}</strong>
            </span>
            <button className="close" onClick={remove}>
              Remove
            </button>
          </div>
          {repositoryChoice}
          {repository && <ClaudeTokenSecret repository={repository} secret={claudeToken} />}
        </>
      )}
      {appId === null && (
        <>
          <p className="muted">
            A task can run on a GitHub Actions runner instead of this Mac. Its access to the repository comes from a GitHub App of yours.
          </p>
          {repositoryChoice}
          <SetUpGitHub waiting={waiting} disabled={!repository} setUp={setUp} />
          {!waiting && <ExistingGitHubAppForm onSaved={setAppId} />}
        </>
      )}
      {error && <p className="error">{error}</p>}
    </section>
  );
}
