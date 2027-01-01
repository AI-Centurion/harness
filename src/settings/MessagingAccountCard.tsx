import { type ReactNode, useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import type { AccountStatus } from "../inbox/types";
import { invoke, isRemote } from "../transport";
import { SettingsCard, SettingsCardBody } from "./window/SettingsCard";
import { SettingsRow } from "./window/SettingsRow";
import { StatusPill } from "./window/StatusPill";

export const isLinked = (s: AccountStatus) => s.state === "connecting" || s.state === "connected" || s.state === "disconnected";

// One messaging service: linking its account, on the Mac only, how far that is, and unlinking it. `command` names its
// commands, as in link_<command>; `before` shows while nothing is linked, and `linking` what the phone must scan or tap.
export function MessagingAccountCard(props: {
  name: string;
  command: string;
  help?: ReactNode;
  before?: ReactNode;
  // The ways to link an account: each button's label and what its link command gets. The first is the main one.
  ways: { label: string; args?: Record<string, unknown> }[];
  linking: (status: AccountStatus) => ReactNode;
  showLinked: (linked: boolean) => void;
}) {
  const { name, command, help, before, ways, linking, showLinked } = props;
  const [tick, setTick] = useState({});
  const status = usePolled<AccountStatus>(`${command}_status`, {}, tick).value;
  const [unlinking, setUnlinking] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // What to scan or tap comes a moment after linking starts, and a code is replaced every 20 to 30 seconds.
  const waiting = status !== null && ["starting", "linking", "connecting"].includes(status.state);
  useEffect(() => {
    if (!waiting) return;
    const timer = setInterval(() => setTick({}), 1000);
    return () => clearInterval(timer);
  }, [waiting]);
  useEffect(() => void (status && showLinked(isLinked(status))), [status?.state]);

  const run = (cmd: string, args?: Record<string, unknown>) =>
    invoke(cmd, args)
      .then(() => setError(null), (e) => setError(String(e)))
      .finally(() => (setUnlinking(false), setTick({})));
  const unlink = () => run(`unlink_${command}`);
  const shown = status && linking(status);

  return (
    <SettingsCard
      icon="phone"
      tone="ok"
      title={name}
      help={help}
      end={status && <AccountState status={status} ways={ways} link={(args) => run(`link_${command}`, args)} cancel={unlink} />}
    >
      {status && !isLinked(status) && before}
      {shown && <SettingsCardBody>{shown}</SettingsCardBody>}
      {status && isLinked(status) && (
        <SettingsRow name={status.account || `${name} account`} note={unlinking ? "Harness deletes its copy of your chats. Your phone keeps them." : "New messages open a tab in Collaborate"}>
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
              <button className="close" data-danger onClick={unlink}>
                Unlink and delete
              </button>
            </>
          )}
        </SettingsRow>
      )}
      {(error || status?.error) && <p className="error">{error || status?.error}</p>}
    </SettingsCard>
  );
}

// The end of the heading: the buttons that link an account, or how far that is.
function AccountState({ status, ways, link, cancel }: { status: AccountStatus; ways: { label: string; args?: Record<string, unknown> }[]; link: (args?: Record<string, unknown>) => void; cancel: () => void }) {
  if (status.state === "connected") return <StatusPill tone="ok">Connected</StatusPill>;
  if (isLinked(status)) return <StatusPill tone="muted">{status.state === "connecting" ? "Connecting…" : "Disconnected"}</StatusPill>;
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
  return ways.map((w, i) => (
    <button key={w.label} className="close" data-primary={i === 0 || undefined} onClick={() => link(w.args)}>
      {w.label}
    </button>
  ));
}
