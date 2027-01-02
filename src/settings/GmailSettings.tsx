import { useEffect, useId, useState } from "react";
import { HelpTip } from "../HelpTip";
import { invoke } from "../transport";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// The Settings page for Gmail: signing in to the account whose email shows, which emails open a tab, and its muted
// threads.
export function GmailSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <>
      <MessagingAccountCard
        service="gmail"
        help={
          <HelpTip about="Gmail">
            <p>You allow Harness on Google's page in your browser. The sign-in stays in this Mac's Keychain, and is separate from the one for Drive and contacts.</p>
            <p>Harness copies your emails to this Mac. It marks them read in Gmail as you read them, and sends only what you send. Claude reads an email only when you bring it in.</p>
            <p>Google asks you to sign in again every 7 days, as it has not verified Harness. Your emails here stay.</p>
          </HelpTip>
        }
        before={<SettingsRow name="Read and answer email in Collaborate" note="Opens Google's sign-in in your browser" />}
        linking={(s) => (s.state === "linking" ? "Answer on Google's page in your browser." : null)}
        linkLabel="Sign in with Google"
        keeper="Gmail"
        messages="emails"
        unlinkLabel="Sign out"
        linkedNote="New emails open a tab in Collaborate"
        showConnected={showConnected}
      >
        <TabEmailsRow />
      </MessagingAccountCard>
      <MutedConversations service="gmail" />
    </>
  );
}

function TabEmailsRow() {
  const id = useId();
  const [emails, setEmails] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = () => invoke<string>("gmail_tab_emails").then(setEmails);
  useEffect(() => void load().catch((e) => setError(String(e))), []);
  const choose = (chosen: string) => {
    setEmails(chosen);
    invoke("set_gmail_tab_emails", { emails: chosen }).then(
      () => setError(null),
      (e) => (setError(String(e)), load().catch(() => {})),
    );
  };
  return (
    <>
      <SettingsRow name="Emails that open a tab" note="Find the others under Messages" htmlFor={id}>
        <select id={id} disabled={emails === null} value={emails ?? "primary"} onChange={(e) => choose(e.target.value)}>
          <option value="primary">Primary inbox only</option>
          <option value="inbox">Everything in the inbox</option>
          <option value="none">None</option>
        </select>
      </SettingsRow>
      {error && <p className="error">{error}</p>}
    </>
  );
}
