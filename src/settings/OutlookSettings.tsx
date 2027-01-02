import { HelpTip } from "../HelpTip";
import { EmailSettings } from "./EmailSettings";

// The Settings page for Outlook, for personal and work accounts. Its choice of emails that open a tab rests on
// Outlook's Focused inbox.
export function OutlookSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <EmailSettings
      service="outlook"
      help={
        <HelpTip about="Outlook">
          <p>You allow Harness on Microsoft's page in your browser, with a personal, work or school account. The sign-in stays in this Mac's Keychain.</p>
          <p>Harness copies your emails to this Mac. It marks them read in Outlook as you read them, and sends only what you send. Claude reads an email only when you bring it in.</p>
          <p>Some organizations let an app in only once their administrator has allowed it.</p>
        </HelpTip>
      }
      signInSite="Microsoft"
      linkLabel="Sign in with Microsoft"
      tabEmailsChoices={[
        { value: "focused", label: "Focused inbox only" },
        { value: "inbox", label: "Everything in the inbox" },
        { value: "none", label: "None" },
      ]}
      showConnected={showConnected}
    />
  );
}
