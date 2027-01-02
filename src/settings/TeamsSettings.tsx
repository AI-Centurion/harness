import { HelpTip } from "../HelpTip";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// The Settings page for Microsoft Teams: signing in to the work or school account whose chats show, and its muted
// chats. Microsoft's refusals, such as an organization whose administrator must approve Harness first, come as the
// card's error.
export function TeamsSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <>
      <MessagingAccountCard
        service="teams"
        help={
          <HelpTip about="Microsoft Teams">
            <p>You sign in on Microsoft's page in your browser. The sign-in stays in this Mac's Keychain.</p>
            <p>Harness copies your one-to-one and group chats to this Mac. It marks them read in Teams as you read them, and sends only what you send. Claude reads a chat only when you bring it in.</p>
            <p>Some organizations let only their administrator approve apps. Microsoft then asks you to request approval; once it is given, sign in again.</p>
            <p>Mute here mutes a chat in Harness only. To remove Harness from your account, use the apps page of your Microsoft account.</p>
          </HelpTip>
        }
        before={<SettingsRow name="Work and school accounts only" note="Personal Microsoft accounts don't work" />}
        linking={(s) => (s.state === "linking" ? "Answer on Microsoft's page in your browser." : null)}
        linkLabel="Sign in with Microsoft"
        keeper="Teams"
        showConnected={showConnected}
      />
      <MutedConversations service="teams" />
    </>
  );
}
