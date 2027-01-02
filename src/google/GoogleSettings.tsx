import { useEffect } from "react";
import { HelpTip } from "../HelpTip";
import { isRemote } from "../transport";
import { SettingsCard } from "../settings/window/SettingsCard";
import { SettingsRow } from "../settings/window/SettingsRow";
import { StatusPill } from "../settings/window/StatusPill";
import { type GoogleAccount, useGoogleAccount } from "./useGoogleAccount";

// The Settings page for Google: signing in with the browser, who is signed in, and disconnecting, on the Mac only.
// `showConnected` gets whether someone is signed in.
export function GoogleSettings({ showConnected }: { showConnected: (connected: boolean) => void }) {
  const account = useGoogleAccount();
  const { email, waiting, error, cancelSignIn, signOut } = account;
  useEffect(() => void (email !== undefined && showConnected(email !== null)), [email]);
  return (
    <>
      <SettingsCard
        icon="drive"
        tone="ok"
        title="Google"
        help={
          <HelpTip about="Google">
            <p>You allow Harness on Google's page in your browser. The sign-in stays in this Mac's Keychain.</p>
            <p>Harness reads your Drive to find documents. Those you add to a project are copied to this Mac for its agents, and refreshed every ten minutes. Harness never changes them.</p>
            <p>It changes your contacts only when you rename a messaging tab.</p>
          </HelpTip>
        }
        end={<ConnectionState account={account} />}
      >
        {email && (
          <SettingsRow icon="person" name={email} note="Drive documents and contacts">
            {!isRemote && (
              <button className="close" onClick={() => void signOut()}>
                Disconnect
              </button>
            )}
          </SettingsRow>
        )}
        {waiting && (
          <SettingsRow name="Answer on Google's page in your browser">
            <button className="close" onClick={cancelSignIn}>
              Cancel
            </button>
          </SettingsRow>
        )}
        {error && <p className="error">{error}</p>}
      </SettingsCard>
      {isRemote && email !== undefined && <p className="settings-note">{email ? "Disconnect" : "Connect"} Google in Harness on your Mac.</p>}
    </>
  );
}

function ConnectionState({ account: { email, waiting, signIn } }: { account: GoogleAccount }) {
  if (email) return <StatusPill tone="ok">Connected</StatusPill>;
  if (email === undefined || waiting) return null;
  if (isRemote) return <StatusPill tone="muted">Not connected</StatusPill>;
  return (
    <button className="close" data-primary onClick={() => void signIn()}>
      Sign in with Google
    </button>
  );
}
