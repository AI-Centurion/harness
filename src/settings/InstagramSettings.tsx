import { HelpTip } from "../HelpTip";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// The Settings page for Instagram: signing in to the account whose direct messages show, and its muted conversations.
export function InstagramSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <>
      <MessagingAccountCard
        service="instagram"
        help={
          <HelpTip about="Instagram">
            Sign in on Instagram's own page, in a window that keeps nothing once closed. The sign-in stays on this Mac, and gives Harness access to that account. Instagram does not offer this link to other apps, so it may stop working.
          </HelpTip>
        }
        before={<SettingsRow name="Use a spare account" note="This link is unofficial, so Instagram may restrict or ban the account" />}
        linkLabel="Sign in to Instagram"
        keeper="Instagram"
        showConnected={showConnected}
      />
      <MutedConversations service="instagram" />
    </>
  );
}
