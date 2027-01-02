import { LinkingCode } from "../inbox/LinkingCode";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// The Settings page for WhatsApp: linking it with a QR code, and its muted conversations.
export function WhatsAppSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <>
      <MessagingAccountCard
        service="whatsapp"
        before={<SettingsRow name="Use a spare number" note="This link is unofficial, so WhatsApp may ban the number" />}
        linkLabel="Link WhatsApp"
        linking={({ code }) => code && <LinkingCode code={code} label="QR code for linking WhatsApp" steps={["Open WhatsApp on the phone.", "Go to Settings, then Linked devices.", "Tap Link a device and scan this code."]} />}
        showConnected={showConnected}
      />
      <MutedConversations service="whatsapp" />
    </>
  );
}
