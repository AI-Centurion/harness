import { HelpTip } from "../HelpTip";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// The Settings page for LinkedIn: signing in to the account whose messages show, and its muted conversations.
export function LinkedInSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <>
      <MessagingAccountCard
        service="linkedin"
        help={
          <HelpTip about="LinkedIn">
            Sign in on LinkedIn's own page, in a window that keeps nothing once closed. The sign-in stays on this Mac, and gives Harness access to that account's messages. LinkedIn's rules prohibit software that automates its site, so it may restrict the account, and this link may stop working. Harness sends only what you send, tells no one you have read their messages, and leaves out sponsored messages.
          </HelpTip>
        }
        before={<SettingsRow name="LinkedIn prohibits this kind of software and can restrict the account." />}
        linkLabel="Sign in to LinkedIn"
        keeper="LinkedIn"
        showConnected={showConnected}
      />
      <MutedConversations service="linkedin" />
    </>
  );
}
