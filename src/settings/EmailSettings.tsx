import { type ReactNode, useEffect, useId, useState } from "react";
import { type EmailService, SERVICE_NAMES } from "../inbox/types";
import { invoke } from "../transport";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// A choice of which new emails open a tab in Collaborate, as `<service>_tab_emails` names it. The first is the default.
export type TabEmailsChoice = { value: string; label: string };

// The Settings page of an email service: signing in to the account whose email shows, on `signInSite`'s page in the
// browser, which emails open a tab, and its muted threads. Gmail's and Outlook's pages fill it in.
export function EmailSettings(props: { service: EmailService; help: ReactNode; signInSite: string; linkLabel: string; tabEmailsChoices: TabEmailsChoice[]; showConnected: (linked: boolean) => void }) {
  const { service, help, signInSite, linkLabel, tabEmailsChoices, showConnected } = props;
  return (
    <>
      <MessagingAccountCard
        service={service}
        help={help}
        before={<SettingsRow name="Read and answer email in Collaborate" note={`Opens ${signInSite}'s sign-in in your browser`} />}
        linking={(s) => (s.state === "linking" ? `Answer on ${signInSite}'s page in your browser.` : null)}
        linkLabel={linkLabel}
        keeper={SERVICE_NAMES[service]}
        messages="emails"
        unlinkLabel="Sign out"
        linkedNote="New emails open a tab in Collaborate"
        showConnected={showConnected}
      >
        <TabEmailsRow service={service} choices={tabEmailsChoices} />
      </MessagingAccountCard>
      <MutedConversations service={service} />
    </>
  );
}

function TabEmailsRow({ service, choices }: { service: EmailService; choices: TabEmailsChoice[] }) {
  const id = useId();
  const [emails, setEmails] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = () => invoke<string>(`${service}_tab_emails`).then(setEmails);
  useEffect(() => void load().catch((e) => setError(String(e))), [service]);
  const choose = (chosen: string) => {
    setEmails(chosen);
    invoke(`set_${service}_tab_emails`, { emails: chosen }).then(
      () => setError(null),
      (e) => (setError(String(e)), load().catch(() => {})),
    );
  };
  return (
    <>
      <SettingsRow name="Emails that open a tab" note="Find the others under Messages" htmlFor={id}>
        <select id={id} disabled={emails === null} value={emails ?? choices[0].value} onChange={(e) => choose(e.target.value)}>
          {choices.map((c) => (
            <option key={c.value} value={c.value}>
              {c.label}
            </option>
          ))}
        </select>
      </SettingsRow>
      {error && <p className="error">{error}</p>}
    </>
  );
}
