import { HelpTip } from "../HelpTip";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// The Settings page for Facebook Messenger: signing in to the personal Facebook account whose chats show, and its muted
// conversations.
export function MessengerSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <>
      <MessagingAccountCard
        service="messenger"
        help={
          <HelpTip about="Facebook Messenger">
            Sign in on Facebook's own page, in a window that keeps nothing once closed. The sign-in stays on this Mac, and gives Harness access to that account's chats. Facebook does not offer this link to other apps, so it may stop working.
          </HelpTip>
        }
        before={<SettingsRow name="Facebook may lock the account" note="This link is unofficial, so Facebook may ask you to confirm it's you" />}
        linkLabel="Sign in to Facebook"
        keeper="Facebook"
        showConnected={showConnected}
      />
      <MutedConversations service="messenger" />
    </>
  );
}
