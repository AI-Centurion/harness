import { type FormEvent, useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";
import { type JiraAccount, loadJiraAccount, setJiraAccount, useSavedJiraAccount } from "../jira/jiraAccount";

// The Settings tab for Jira: connecting with a site address, an email and an API token, who is connected, and
// disconnecting. Connecting and disconnecting work on the Mac only; the phone shows the state.
export function JiraSettings() {
  const account = useSavedJiraAccount();
  const [error, setError] = useState<string | null>(null);

  useEffect(() => void loadJiraAccount().catch((e) => setError(String(e))), []);

  async function disconnect() {
    setError(null);
    try {
      await invoke("disconnect_jira");
      setJiraAccount(null);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="jira-settings">
      {account && (
        <div className="settings-row">
          <span>
            Connected to <strong>{account.site}</strong> as {account.name} ({account.email})
          </span>
          {!isRemote && (
            <button className="close" onClick={disconnect}>
              Disconnect
            </button>
          )}
        </div>
      )}
      {account === null && (isRemote ? <p className="muted">Not connected. You can connect Jira in Harness on your Mac.</p> : <ConnectForm />)}
      {error && <p className="error">{error}</p>}
    </div>
  );
}

function ConnectForm() {
  const [site, setSite] = useState("");
  const [email, setEmail] = useState("");
  const [token, setToken] = useState("");
  const [connecting, setConnecting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function connect(e: FormEvent) {
    e.preventDefault();
    setConnecting(true);
    setError(null);
    try {
      setJiraAccount(await invoke<JiraAccount>("connect_jira", { site: site.trim(), email: email.trim(), token: token.trim() }));
    } catch (e) {
      setError(String(e));
      setConnecting(false);
    }
  }

  return (
    <form onSubmit={connect}>
      <p className="muted">Connect Jira Cloud to list its issues in the sidebar and turn them into tickets.</p>
      <label>
        Site address
        <input placeholder="your-company.atlassian.net" autoCapitalize="none" autoCorrect="off" spellCheck={false} value={site} onChange={(e) => setSite(e.target.value)} />
      </label>
      <label>
        Email you sign in to Jira with
        <input type="email" autoComplete="off" value={email} onChange={(e) => setEmail(e.target.value)} />
      </label>
      <label>
        API token
        <input type="password" autoComplete="off" value={token} onChange={(e) => setToken(e.target.value)} />
      </label>
      {error && <p className="error">{error}</p>}
      <div className="settings-row">
        <button className="primary" disabled={connecting || !site.trim() || !email.trim() || !token.trim()}>
          {connecting ? "Connecting…" : "Connect"}
        </button>
        <HelpTip about="API token" links={[HELP_LINKS.jiraToken]}>
          Create a token on your Atlassian account page. One with scopes needs read:jira-work, write:jira-work and
          read:jira-user. Harness keeps it in this Mac's Keychain.
        </HelpTip>
      </div>
    </form>
  );
}
