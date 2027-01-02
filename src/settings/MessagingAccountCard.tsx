import { type ReactNode, useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import type { AccountStatus } from "../inbox/types";
import { invoke, isRemote } from "../transport";
import { SERVICES } from "./connections/services";
import { SettingsCard, SettingsCardBody } from "./window/SettingsCard";
import { SettingsRow } from "./window/SettingsRow";
import { LinkButton, MessagingAccountState } from "./MessagingAccountState";

export const isLinked = (s: AccountStatus) => s.state === "connecting" || s.state === "connected" || s.state === "disconnected";

// One messaging service: linking its account, on the Mac only, how far that is, and unlinking it. `before` shows while nothing is linked, and `warning` too, with the link button below it instead of in the heading; and `linking` what the phone must scan or tap. `keeper`: who still has the `messages` once Harness deletes its copy, on the press of `unlinkLabel`. `children`: more rows while an account is linked.
export function MessagingAccountCard(props: {
  service: "whatsapp" | "google_messages" | "instagram" | "messenger" | "telegram" | "discord" | "linkedin" | "gmail" | "teams";
  help?: ReactNode;
  before?: ReactNode;
  warning?: ReactNode;
  linkLabel: string;
  keeper?: string;
  messages?: string;
  unlinkLabel?: string;
  linkedNote?: string;
  children?: ReactNode;
  linking?: (status: AccountStatus) => ReactNode;
  showConnected: (linked: boolean) => void;
}) {
  const { service, help, before, warning, linkLabel, keeper = "Your phone", messages = "chats", unlinkLabel = "Disconnect", linkedNote = "New messages open a tab in Collaborate", children, linking, showConnected } = props;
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
  const link = () => run(`link_${service}`);
  const shown = status && linking?.(status);
  const linkBelowWarning = warning !== undefined && !isRemote && status?.state === "unlinked";

  return (
    <SettingsCard
      icon={icon}
      tone={tone}
      title={name}
      help={help}
      end={status && !linkBelowWarning && <MessagingAccountState status={status} linkLabel={linkLabel} link={link} cancel={unlink} />}
    >
      {status && !isLinked(status) && before}
      {status && !isLinked(status) && warning}
      {linkBelowWarning && (
        <div className="settings-card-body settings-link-below-warning">
          <LinkButton label={linkLabel} link={link} />
        </div>
      )}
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
