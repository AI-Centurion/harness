import { HelpTip } from "../HelpTip";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// The Settings page for Google Messages, the texts of an Android phone: pairing the phone, and its muted conversations.
export function GoogleMessagesSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <>
      <MessagingAccountCard
        service="google_messages"
        help={
          <HelpTip about="Google Messages">
            Sign in with the Google account the phone's Google Messages app uses. The sign-in stays on this Mac, and gives Harness access to that account's texts. Google does not offer this link to other apps, so it may stop working.
          </HelpTip>
        }
        before={<SettingsRow name="Texts from an Android phone" note="On the phone: Google Messages, your picture, Device pairing, and sign in there" />}
        linkLabel="Sign in with Google"
        linking={({ emoji }) =>
          emoji && (
            <div className="inbox-link">
              <span className="inbox-link-emoji">{emoji}</span>
              <p>Open Google Messages on the phone and tap this emoji.</p>
            </div>
          )
        }
        showConnected={showConnected}
      />
      <MutedConversations service="google_messages" />
    </>
  );
}
