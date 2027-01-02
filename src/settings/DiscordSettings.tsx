import { HelpTip } from "../HelpTip";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// The Settings page for Discord: signing in to the personal account whose direct messages, groups and server mentions
// show, and its muted conversations.
export function DiscordSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <>
      <MessagingAccountCard
        service="discord"
        help={
          <HelpTip about="Discord">
            Sign in on Discord's own page, in a window that keeps nothing once closed; two-factor and captcha steps work there as usual. The sign-in stays on this Mac, and gives Harness access to that account. Discord's terms do not allow other programs on a personal account, so Discord may lock or close it, and this link may stop working.
          </HelpTip>
        }
        warning={<SettingsRow name="Discord may close this account" note="Discord does not allow other programs on a personal account" />}
        linkLabel="Sign in to Discord"
        keeper="Discord"
        showConnected={showConnected}
      />
      <MutedConversations service="discord" />
    </>
  );
}
