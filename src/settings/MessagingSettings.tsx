import { useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import { LinkingCode } from "../inbox/LinkingCode";
import type { Conversation, WhatsappStatus } from "../inbox/types";
import { invoke, isRemote } from "../transport";
import { SettingsCard, SettingsCardBody, SettingsRows } from "./window/SettingsCard";
import { SettingsRow } from "./window/SettingsRow";
import { StatusPill } from "./window/StatusPill";

const isLinked = (s: WhatsappStatus) => s.state === "connecting" || s.state === "connected" || s.state === "disconnected";

// The Settings tab for the messaging services whose conversations show in Collaborate: linking and unlinking WhatsApp,
// on the Mac only, and the muted conversations. `showState` gets what the list of settings pages says about it.
export function MessagingSettings({ showState }: { showState: (state: string) => void }) {
  const [tick, setTick] = useState({});
  const status = usePolled<WhatsappStatus>("whatsapp_status", {}, tick).value;
  const muted = (usePolled<Conversation[]>("inbox_conversations", {}, tick).value || []).filter((c) => c.muted);
  const [unlinking, setUnlinking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // The code to scan comes a moment after linking starts, and is replaced every 20 seconds.
  const waiting = status !== null && ["starting", "linking", "connecting"].includes(status.state);
  useEffect(() => {
    if (!waiting) return;
    const timer = setInterval(() => setTick({}), 1000);
    return () => clearInterval(timer);
  }, [waiting]);
  useEffect(() => void (status && showState(isLinked(status) ? "Linked" : "Not linked")), [status?.state]);

  const run = (cmd: string, args?: Record<string, unknown>) =>
    invoke(cmd, args)
      .then(() => setError(null), (e) => setError(String(e)))
      .finally(() => (setUnlinking(false), setTick({})));

  return (
    <>
      <SettingsCard
        icon="phone"
        tone="ok"
        title="WhatsApp"
        end={status && <WhatsappEnd status={status} link={() => run("link_whatsapp")} cancel={() => run("unlink_whatsapp")} />}
      >
        {status && !isLinked(status) && <SettingsRow name="Use a spare number" note="This link is unofficial, so WhatsApp may ban the number" />}
        {status?.code && (
          <SettingsCardBody>
            <LinkingCode code={status.code} />
          </SettingsCardBody>
        )}
        {status && isLinked(status) && (
          <SettingsRow name={status.account ?? "WhatsApp account"} note={unlinking ? "Harness deletes its copy of your chats. Your phone keeps them." : "New messages open a tab in Collaborate"}>
            {!isRemote && !unlinking && (
              <button className="close" onClick={() => setUnlinking(true)}>
                Unlink
              </button>
            )}
            {unlinking && (
              <>
                <button className="close" onClick={() => setUnlinking(false)}>
                  Keep
                </button>
                <button className="close" data-danger onClick={() => run("unlink_whatsapp")}>
                  Unlink and delete
                </button>
              </>
            )}
          </SettingsRow>
        )}
        {(error || status?.error) && <p className="error">{error || status?.error}</p>}
      </SettingsCard>
      {muted.length > 0 && (
        <SettingsRows title="Muted conversations">
          {muted.map((c) => (
            <SettingsRow key={c.id} name={c.name} note="New messages open no tab">
              <button className="close" onClick={() => run("mute_inbox_conversation", { conversation: c.id, muted: false })}>
                Unmute
              </button>
            </SettingsRow>
          ))}
        </SettingsRows>
      )}
    </>
  );
}

// The end of WhatsApp's heading: the button that links an account, or how far that is.
function WhatsappEnd({ status, link, cancel }: { status: WhatsappStatus; link: () => void; cancel: () => void }) {
  if (status.state === "connected") return <StatusPill tone="ok">Connected</StatusPill>;
  if (isLinked(status)) return <StatusPill tone="muted">{status.state === "connecting" ? "Connecting…" : "Disconnected"}</StatusPill>;
  if (isRemote) return <StatusPill tone="muted">Link it on the Mac</StatusPill>;
  if (status.state === "linking")
    return (
      <button className="close" onClick={cancel}>
        Cancel
      </button>
    );
  return (
    <button className="close" data-primary disabled={status.state === "starting"} onClick={link}>
      {status.state === "starting" ? "Starting…" : "Link WhatsApp"}
    </button>
  );
}
