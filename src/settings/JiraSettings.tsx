import { type FormEvent, useEffect, useState } from "react";
import { invoke, isRemote } from "../transport";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";
import { SettingsCard, SettingsCardBody } from "./window/SettingsCard";
import { SettingsField } from "./window/SettingsField";
import { SettingsRow } from "./window/SettingsRow";
import { StatusPill } from "./window/StatusPill";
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
    <>
      <SettingsCard
        icon="checkbox"
        tone="series-1"
        title="Jira"
        help={
          <HelpTip about="Jira" links={[HELP_LINKS.jiraToken]}>
            <p>Lists Jira Cloud issues in the sidebar, where you can turn them into tickets.</p>
            <p>
              Create an API token on your Atlassian account page. One with scopes needs read:jira-work, write:jira-work and read:jira-user. Harness keeps
              it in this Mac's Keychain.
            </p>
          </HelpTip>
        }
        end={account !== undefined && (account ? <StatusPill tone="ok">Connected</StatusPill> : <StatusPill tone="muted">Not connected</StatusPill>)}
      >
        {account && (
          <>
            <SettingsRow icon="cloud" name={account.site} />
            <SettingsRow icon="person" name={account.name} note={account.email}>
              {!isRemote && (
                <button className="close" onClick={disconnect}>
                  Disconnect
                </button>
              )}
            </SettingsRow>
          </>
        )}
        {account === null && !isRemote && <ConnectForm />}
        {error && <p className="error">{error}</p>}
      </SettingsCard>
      {isRemote && account !== undefined && <p className="settings-note">{account ? "Disconnect" : "Connect"} Jira in Harness on your Mac.</p>}
    </>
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
    <SettingsCardBody>
      <form onSubmit={connect}>
        <SettingsField label="Site">
          <input placeholder="your-company.atlassian.net" autoCapitalize="none" autoCorrect="off" spellCheck={false} value={site} onChange={(e) => setSite(e.target.value)} />
        </SettingsField>
        <SettingsField label="Email">
          <input type="email" autoComplete="off" value={email} onChange={(e) => setEmail(e.target.value)} />
        </SettingsField>
        <SettingsField label="API token">
          <input type="password" autoComplete="off" value={token} onChange={(e) => setToken(e.target.value)} />
        </SettingsField>
        {error && <p className="error">{error}</p>}
        <div className="settings-buttons">
          <button className="close" data-primary disabled={connecting || !site.trim() || !email.trim() || !token.trim()}>
            {connecting ? "Connecting…" : "Connect"}
          </button>
        </div>
      </form>
    </SettingsCardBody>
  );
}
