import { invoke } from "../transport";
import { ExternalIcon, GitHubIcon } from "../icons";

export const describeRefreshError = (error: string | null) => error && `Could not refresh this pull request: ${error}`;

// `onError` gets the failure, or null once opening works.
export function OpenOnGitHubButton({ cwd, number, onError }: { cwd: string; number: number; onError: (error: string | null) => void }) {
  return (
    <button
      className="open github"
      onClick={() => invoke("open_pull_request", { cwd, number }).then(() => onError(null), (e) => onError(String(e)))}
      aria-label="Open on GitHub"
      title="Open on GitHub"
    >
      <GitHubIcon />
      <ExternalIcon />
    </button>
  );
}
