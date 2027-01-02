import { useState } from "react";
import { usePolled } from "../chat/useChats";
import { HelpTip } from "../HelpTip";
import type { AccountStatus } from "../inbox/types";
import { invoke, isRemote } from "../transport";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { SettingsRow } from "./window/SettingsRow";

// What macOS must allow first: Full Disk Access to read the chats, and control of the Messages app to send replies.
type MissingAccess = "full_disk_access" | "automation";
type IPhoneMessagesStatus = AccountStatus & { missing_access: MissingAccess | null };

const ACCESS_ROWS: Record<MissingAccess, { name: string; note: string }> = {
  full_disk_access: { name: "Allow Full Disk Access", note: "Turn on Harness there, then restart Harness" },
  automation: { name: "Allow Harness to control Messages", note: "To send your replies" },
};

// The Settings page for iPhone Messages, the chats of the Messages app on this Mac: connecting them, what macOS must
// allow first, and the muted conversations.
export function IPhoneMessagesSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  const missing = usePolled<IPhoneMessagesStatus>("iphone_messages_status", {}, null).value?.missing_access ?? null;
  const accessRow = missing && <MissingAccessRow access={missing} />;
  return (
    <>
      <MessagingAccountCard
        service="iphone_messages"
        help={
          <HelpTip about="iPhone Messages">
            Harness reads the chats of the Messages app on this Mac. For texts as well as iMessages, turn on Text Message Forwarding for this Mac on the iPhone, and Messages in iCloud for older chats. macOS asks for Full Disk Access to read them, and the first reply asks whether Harness may control Messages to send it. Harness changes nothing in Messages: a chat read here stays unread there.
          </HelpTip>
        }
        before={accessRow || <SettingsRow name="iMessages and texts on this Mac" note="Sign in to Messages on this Mac with the iPhone's Apple Account" />}
        linkLabel="Connect"
        keeper="The Messages app"
        showConnected={showConnected}
      >
        {accessRow}
      </MessagingAccountCard>
      <MutedConversations service="iphone_messages" />
    </>
  );
}

// One line for what macOS has not allowed yet, with the button that opens System Settings there.
function MissingAccessRow({ access }: { access: MissingAccess }) {
  const [error, setError] = useState<string | null>(null);
  const { name, note } = ACCESS_ROWS[access];
  const open = () => invoke("open_iphone_messages_access", { access }).then(() => setError(null), (e) => setError(String(e)));
  return (
    <SettingsRow name={name} note={error ?? (isRemote ? "Allow it on the Mac" : note)}>
      {!isRemote && (
        <button className="close" data-primary onClick={open}>
          Open System Settings
        </button>
      )}
    </SettingsRow>
  );
}
