import { type ReactNode, useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import type { AccountStatus } from "../inbox/types";
import { invoke, isRemote } from "../transport";
import { SERVICES } from "./connections/services";
import { SettingsCard, SettingsCardBody } from "./window/SettingsCard";
import { SettingsRow } from "./window/SettingsRow";
import { StatusPill } from "./window/StatusPill";

export const isLinked = (s: AccountStatus) => s.state === "connecting" || s.state === "connected" || s.state === "disconnected";

// One messaging service: linking its account, on the Mac only, how far that is, and unlinking it. `before` shows while nothing is linked, and `linking` what the phone must scan or tap. `keeper`: who still has the `messages` once Harness deletes its copy, on the press of `unlinkLabel`. `children`: more rows while an account is linked.
export function MessagingAccountCard(props: {
  service: "whatsapp" | "google_messages" | "instagram" | "messenger" | "telegram" | "linkedin" | "gmail";
  help?: ReactNode;
  before?: ReactNode;
  linkLabel: string;
  keeper?: string;
  messages?: string;
  unlinkLabel?: string;
  linkedNote?: string;
  children?: ReactNode;
  linking?: (status: AccountStatus) => ReactNode;
  showConnected: (linked: boolean) => void;
}) {
  const { service, help, before, linkLabel, keeper = "Your phone", messages = "chats", unlinkLabel = "Disconnect", linkedNote = "New messages open a tab in Collaborate", children, linking, showConnected } = props;
  const { name, icon, tone } = SERVICES.find((s) => s.id === service)!;
  const [tick, setTick] = useState({});
  const status = usePolled<AccountStatus>(`${service}_status`, {}, tick).value;
  const [unlinking, setUnlinking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // What to scan or tap comes a moment after linking starts, and a code is replaced every 20 to 30 seconds. Once a
  // password is accepted, linking goes on.
  const waiting = status !== null && ["starting", "linking", "password", "connecting"].includes(status.state);
  useEffect(() => {
    if (!waiting) return;
    const timer = setInterval(() => setTick({}), 1000);
    return () => clearInterval(timer);
  }, [waiting]);
  useEffect(() => void (status && showConnected(isLinked(status))), [status?.state]);

  const run = (cmd: string) =>
    invoke(cmd)
      .then(() => setError(null), (e) => setError(String(e)))
      .finally(() => (setUnlinking(false), setTick({})));
  const unlink = () => run(`unlink_${service}`);
  const shown = status && linking?.(status);

  return (
    <SettingsCard
      icon={icon}
      tone={tone}
      title={name}
      help={help}
      end={status && <AccountState status={status} linkLabel={linkLabel} link={() => run(`link_${service}`)} cancel={unlink} />}
    >
      {status && !isLinked(status) && before}
      {shown && <SettingsCardBody>{shown}</SettingsCardBody>}
      {status && isLinked(status) && (
        <SettingsRow name={status.account || `${name} account`} note={unlinking ? `Harness deletes its copy of your ${messages}. ${keeper} keeps them.` : linkedNote}>
          {!isRemote && !unlinking && (
            <button className="close" onClick={() => setUnlinking(true)}>
              {unlinkLabel}
            </button>
          )}
          {unlinking && (
            <>
              <button className="close" onClick={() => setUnlinking(false)}>
                Keep
              </button>
              <button className="close" data-danger onClick={unlink}>
                {unlinkLabel} and delete
              </button>
            </>
          )}
        </SettingsRow>
      )}
      {status && isLinked(status) && children}
      {(error || status?.error) && <p className="error">{error || status?.error}</p>}
    </SettingsCard>
  );
}

// The end of the heading: the button that links an account, or how far that is.
function AccountState({ status, linkLabel, link, cancel }: { status: AccountStatus; linkLabel: string; link: () => void; cancel: () => void }) {
  if (status.state === "connected") return <StatusPill tone="ok">Connected</StatusPill>;
  if (isLinked(status)) return <StatusPill tone="muted">{status.state === "connecting" ? "Connecting…" : "No connection"}</StatusPill>;
  if (isRemote) return <StatusPill tone="muted">Link it on the Mac</StatusPill>;
  if (status.state !== "unlinked")
    return (
      <>
        {status.state === "starting" && <StatusPill tone="muted">Starting…</StatusPill>}
        <button className="close" onClick={cancel}>
          Cancel
        </button>
      </>
    );
  return (
    <button className="close" data-primary onClick={link}>
      {linkLabel}
    </button>
  );
}
