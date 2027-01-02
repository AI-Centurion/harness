import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type AccountStatus, type Conversation, SERVICE_NAMES } from "./types";

// The line over a conversation: its service, and the Mute button. An email thread has the account's address and its
// subject too.
export function ConversationAbout({ conversation, onMute }: { conversation: Conversation; onMute: () => void }) {
  const isEmail = conversation.service === "gmail";
  const service = SERVICE_NAMES[conversation.service];
  return (
    <>
      <p className="slack-about muted">
        {isEmail ? <GmailAccount name={service} /> : `${service} ${conversation.group ? "group" : "chat"}`}
        <button className="slack-mute" title={muteTitle(conversation.service)} onClick={onMute}>
          Mute
        </button>
      </p>
      {isEmail && <h3 className="email-subject">{conversation.name}</h3>}
    </>
  );
}

// Teams keeps its own muted chats out of Graph's reach, so Harness's Mute is separate from the one in Teams.
function muteTitle(service: string) {
  const title = "Closes the tab, and new messages no longer open it. Unmute on the service's page in Settings.";
  return service === "teams" ? `${title} Mutes it in Harness only, not in Teams.` : title;
}

function GmailAccount({ name }: { name: string }) {
  const [address, setAddress] = useState<string | null>(null);
  useEffect(() => void invoke<AccountStatus>("gmail_status").then((s) => setAddress(s?.account ?? null), () => {}), []);
  return <>{[name, address].filter(Boolean).join(" · ")}</>;
}
