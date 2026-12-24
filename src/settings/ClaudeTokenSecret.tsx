import { type FormEvent, useState } from "react";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";
import type { ProjectRepository } from "./RepositoryChoice";
import type { ClaudeTokenSecretState } from "./useClaudeTokenSecret";

// The main login's name in the back end's answers (accounts.rs `MAIN`).
const MAIN = "@main";

// The Claude token of the chosen repository's GitHub runs: its project's account, or a field for a token when that
// account has none; the question before one already there is replaced; and what came of it.
export function ClaudeTokenSecret({ repository, secret }: { repository: ProjectRepository; secret: ClaudeTokenSecretState }) {
  const [token, setToken] = useState("");
  const { claude_account: account, project_name: project } = repository;
  const pasted = account ? null : token.trim();

  if (secret.alreadyThere) return <ReplaceQuestion replace={() => void secret.save(pasted, true)} keep={secret.reset} />;
  return (
    <form
      onSubmit={(e: FormEvent) => {
        e.preventDefault();
        void secret.save(pasted);
      }}
    >
      {account ? (
        <p>
          Claude account <strong>{account === MAIN ? "Main login" : account}</strong>, from the settings of {project}
        </p>
      ) : (
        <>
          <p className="muted">The Claude account {project} uses has no token that GitHub can use, so paste one.</p>
          <label>
            Claude token
            <input type="password" autoComplete="off" value={token} onChange={(e) => setToken(e.target.value)} />
          </label>
        </>
      )}
      <div className="settings-row">
        <button className="primary" disabled={secret.saving || pasted === ""}>
          {secret.saving ? "Saving…" : "Save Claude token to GitHub"}
        </button>
        <HelpTip about="Claude token" links={[HELP_LINKS.authentication]}>
          Tasks on GitHub sign in to Claude with the repository's secret CLAUDE_CODE_OAUTH_TOKEN. Harness saves the token of the account the
          project is set to use; on Automatic, of the first account that has one. For the main login, create one in
          Settings → Accounts. API keys do not count: run <code>claude setup-token</code> and paste the token it prints.
        </HelpTip>
      </div>
      {secret.saved && <p role="status">The repository has the Claude token.</p>}
      {secret.error && <p className="error">{secret.error}</p>}
    </form>
  );
}

function ReplaceQuestion({ replace, keep }: { replace: () => void; keep: () => void }) {
  return (
    <div className="settings-row">
      <span>The repository already has a Claude token. Replace it?</span>
      <span className="accounts-confirm">
        <button className="close" onClick={replace}>
          Replace
        </button>
        <button className="close" autoFocus onClick={keep}>
          Keep it
        </button>
      </span>
    </div>
  );
}
