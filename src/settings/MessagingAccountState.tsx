import type { AccountStatus } from "../inbox/types";
import { isRemote } from "../transport";
import { isLinked } from "./MessagingAccountCard";
import { StatusPill } from "./window/StatusPill";

// The end of the heading: the button that links an account, or how far that is.
export function MessagingAccountState({ status, linkLabel, link, cancel }: { status: AccountStatus; linkLabel: string; link: () => void; cancel: () => void }) {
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
  return <LinkButton label={linkLabel} link={link} />;
}

export const LinkButton = ({ label, link }: { label: string; link: () => void }) => (
  <button className="close" data-primary onClick={link}>
    {label}
  </button>
);
