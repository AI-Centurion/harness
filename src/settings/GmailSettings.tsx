import { HelpTip } from "../HelpTip";
import { EmailSettings } from "./EmailSettings";

// The Settings page for Gmail. Its choice of emails that open a tab rests on Gmail's inbox tabs.
export function GmailSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <EmailSettings
      service="gmail"
      help={
        <HelpTip about="Gmail">
          <p>You allow Harness on Google's page in your browser. The sign-in stays in this Mac's Keychain, and is separate from the one for Drive and contacts.</p>
          <p>Harness copies your emails to this Mac. It marks them read in Gmail as you read them, and sends only what you send. Claude reads an email only when you bring it in.</p>
          <p>Google warns that it has not verified Harness. To go on, click Advanced, then the link to Harness.</p>
        </HelpTip>
      }
      signInSite="Google"
      linkLabel="Sign in with Google"
      tabEmailsChoices={[
        { value: "primary", label: "Primary inbox only" },
        { value: "inbox", label: "Everything in the inbox" },
        { value: "none", label: "None" },
      ]}
      showConnected={showConnected}
    />
  );
}
