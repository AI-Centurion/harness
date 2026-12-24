import { type FormEvent, useEffect, useState } from "react";
import { invoke } from "../transport";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";
import type { ClaudeTokenSecretState, ClaudeTokenSource } from "./useClaudeTokenSecret";

// The Claude token of the chosen repository's GitHub runs: which account's to save, or a field for one when no account
// has any; the question before one already there is replaced; and what came of it.
export function ClaudeTokenSecret({ secret }: { secret: ClaudeTokenSecretState }) {
  const [accounts, setAccounts] = useState<string[]>();
  const [account, setAccount] = useState("");
  const [token, setToken] = useState("");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<string[]>("accounts_with_claude_token").then(
      (found) => {
        setAccounts(found);
        setAccount(found[0] ?? "");
      },
      (e) => setError(String(e)),
    );
  }, []);

  function save(e: FormEvent) {
    e.preventDefault();
    void secret.save(account ? { account } : { token: token.trim() });
  }

  if (secret.toReplaceWith) return <ReplaceQuestion source={secret.toReplaceWith} secret={secret} />;
  const failure = error ?? secret.error;
  return (
    <form onSubmit={save}>
      {accounts && accounts.length > 0 && (
        <label>
          Claude account
          <select value={account} disabled={secret.saving} onChange={(e) => setAccount(e.target.value)}>
            {accounts.map((name) => (
              <option key={name}>{name}</option>
            ))}
          </select>
        </label>
      )}
      {accounts?.length === 0 && (
        <label>
          Claude token
          <input type="password" autoComplete="off" value={token} onChange={(e) => setToken(e.target.value)} />
        </label>
      )}
      <div className="settings-row">
        <button className="primary" disabled={secret.saving || !(account || token.trim())}>
          {secret.saving ? "Saving…" : "Save Claude token to GitHub"}
        </button>
        <HelpTip about="Claude token" links={[HELP_LINKS.authentication]}>
          Tasks on GitHub sign in to Claude with the repository's secret CLAUDE_CODE_OAUTH_TOKEN. Harness saves the chosen account's token
          there. With no such account, run <code>claude setup-token</code> and paste the token it prints.
        </HelpTip>
      </div>
      {secret.saved && <p role="status">The repository has the Claude token.</p>}
      {failure && <p className="error">{failure}</p>}
    </form>
  );
}

function ReplaceQuestion({ source, secret }: { source: ClaudeTokenSource; secret: ClaudeTokenSecretState }) {
  return (
    <div className="settings-row">
      <span>The repository already has a Claude token. Replace it?</span>
      <span className="accounts-confirm">
        <button className="close" onClick={() => void secret.save(source, true)}>
          Replace
        </button>
        <button className="close" autoFocus onClick={secret.reset}>
          Keep it
        </button>
      </span>
    </div>
  );
}
