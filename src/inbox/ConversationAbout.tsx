import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type AccountStatus, type Conversation, type EmailService, isEmailService, SERVICE_NAMES } from "./types";

// The line over a conversation: its service, and the Mute button. An email thread has the account's address and its
// subject too.
export function ConversationAbout({ conversation, onMute }: { conversation: Conversation; onMute: () => void }) {
  const { service: id } = conversation;
  const service = SERVICE_NAMES[id];
  return (
    <>
      <p className="slack-about muted">
        {isEmailService(id) ? <EmailAccount service={id} name={service} /> : `${service} ${conversation.group ? "group" : "chat"}`}
        <button className="slack-mute" title="Closes the tab, and new messages no longer open it. Unmute on the service's page in Settings." onClick={onMute}>
          Mute
        </button>
      </p>
      {isEmailService(id) && <h3 className="email-subject">{conversation.name}</h3>}
    </>
  );
}

// The email service's name and the address of the account signed in to it.
function EmailAccount({ service, name }: { service: EmailService; name: string }) {
  const [address, setAddress] = useState<string | null>(null);
  useEffect(() => void invoke<AccountStatus>(`${service}_status`).then((s) => setAddress(s?.account ?? null), () => {}), [service]);
  return <>{[name, address].filter(Boolean).join(" · ")}</>;
}
