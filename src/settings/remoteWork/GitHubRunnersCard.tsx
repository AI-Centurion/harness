import { useEffect, useState } from "react";
import { HelpTip } from "../../HelpTip";
import { invoke } from "../../transport";
import { SettingsCard } from "../window/SettingsCard";
import { StatusPill } from "../window/StatusPill";
import { ClaudeTokenChoice } from "./ClaudeTokenChoice";
import { GitHubAppRow } from "./GitHubAppRow";
import { MainTokenRow } from "./MainTokenRow";
import { NeedsRelay } from "./NeedsRelay";
import { RepositoriesWithOwnToken } from "./RepositoriesWithOwnToken";
import { SetUpGitHubApp } from "./SetUpGitHubApp";
import { useRunnerToken } from "./useRunnerToken";

// What queue items that run on a GitHub Actions runner need: a GitHub App, which gives them access to the repository,
// and a Claude account to sign in with. `relaySetUp` is null while that is not known.
export function GitHubRunnersCard({ relaySetUp }: { relaySetUp: boolean | null }) {
  // Undefined until the back end has answered, null when no App is set up.
  const [appId, setAppId] = useState<string | null>();
  const [error, setError] = useState<string | null>(null);
  const token = useRunnerToken(setError);
  useEffect(() => void invoke<string | null>("github_app_id").then(setAppId, (e) => setError(String(e))), []);

  return (
    <SettingsCard
      icon="github"
      tone="accent"
      title="GitHub runners doing queue items"
      waiting={relaySetUp === false}
      help={
        <HelpTip about="GitHub runners doing queue items">
          Queue items can run on GitHub Actions instead of this Mac. GitHub issues are not needed for this. A GitHub App of yours gives the runners
          access to your repositories.
        </HelpTip>
      }
      end={relaySetUp === false ? <NeedsRelay /> : appId !== undefined && <RunnersPill appId={appId} hasToken={token.available} />}
    >
      {relaySetUp && (
        <>
          {appId && <GitHubAppRow appId={appId} removed={() => setAppId(null)} setError={setError} />}
          {appId === null && <SetUpGitHubApp setAppId={setAppId} setError={setError} />}
          <ClaudeTokenChoice token={token} />
          <MainTokenRow saved={token.mainSaved} setSaved={token.setMainSaved} />
          <RepositoriesWithOwnToken setError={setError} />
        </>
      )}
      {error && <p className="error">{error}</p>}
    </SettingsCard>
  );
}

// `hasToken` is null while that is not known.
function RunnersPill({ appId, hasToken }: { appId: string | null; hasToken: boolean | null }) {
  if (!appId) return <StatusPill tone="muted">Not set up</StatusPill>;
  if (hasToken === null) return null;
  return hasToken ? <StatusPill tone="ok">Ready</StatusPill> : <StatusPill tone="error">Needs a Claude token</StatusPill>;
}
