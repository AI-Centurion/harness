import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { ConversationList } from "./ConversationList";
import { ConversationView } from "./ConversationView";
import { LinkWhatsapp } from "./LinkWhatsapp";
import type { Conversation, WhatsappStatus } from "./types";
import { usePolled } from "./usePolled";

// The inbox over the main pane and the queue: every conversation on the left, the picked one on the right. Until a
// WhatsApp account is linked it shows the steps for linking one.
export function InboxPage({ conversations, reload, onClose }: { conversations: Conversation[]; reload: () => void; onClose: () => void }) {
  const [status, reloadStatus] = usePolled<WhatsappStatus>("whatsapp_status", {}, 1000);
  const [openId, setOpenId] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const open = conversations.find((c) => c.id === openId);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && !e.defaultPrevented && onClose();
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);

  const run = (cmd: string) =>
    invoke(cmd).then(
      () => (setError(null), void reloadStatus(), reload()),
      (e) => setError(String(e)),
    );
  const unlink = () => confirm("Unlink WhatsApp? Harness deletes its copy of your chats. Your phone keeps them.") && run("unlink_whatsapp");
  const linked = status && ["connecting", "connected", "disconnected"].includes(status.state);

  return (
    <section className="inbox" aria-label="Inbox">
      <header className="inbox-head">
        <h2>Inbox</h2>
        {linked && (
          <span className="muted" title={status.error ?? undefined}>
            <span className={`inbox-dot ${status.state}`} /> WhatsApp {status.state === "connected" ? status.account : `${status.state}…`}
          </span>
        )}
        {linked && status.state !== "connected" && status.error && <span className="error">{status.error}</span>}
        {error && <span className="error">{error}</span>}
        <span className="inbox-head-end">
          {linked && <button onClick={unlink}>Unlink</button>}
          <button onClick={onClose}>Close</button>
        </span>
      </header>
      {!status ? null : !linked && !conversations.length ? (
        <LinkWhatsapp status={status} onLink={() => run("link_whatsapp")} onCancel={() => run("unlink_whatsapp")} />
      ) : (
        <div className="inbox-panes">
          <div className="inbox-side">
            {!linked && <LinkWhatsapp status={status} onLink={() => run("link_whatsapp")} onCancel={() => run("unlink_whatsapp")} />}
            <ConversationList conversations={conversations} openId={openId} onOpen={setOpenId} />
          </div>
          {open ? <ConversationView key={open.id} conversation={open} reloadList={reload} /> : <p className="inbox-none muted">{conversations.length ? "Pick a conversation." : "Waiting for your phone to send its chats. Keep WhatsApp open on it."}</p>}
        </div>
      )}
    </section>
  );
}
