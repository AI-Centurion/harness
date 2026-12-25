import { StatusPill } from "../settings/window/StatusPill";
import { type RelayLink, type RemoteStatus } from "./remote";

// The relay's address without its scheme.
export const relayHost = (origin: string) => origin.replace(/^\w+:\/\//, "");

export function relayText(relay: RelayLink, origin: string) {
  if (relay.state === "connected") return `Connected to the relay at ${relayHost(origin)}.`;
  if (relay.state === "off") return "Not connected to the relay: phone access and sharing are both off.";
  if (!relay.error) return "Connecting to the relay…";
  const retry = relay.retryIn ? ` Trying again in ${relay.retryIn} s.` : "";
  return `Cannot reach the relay (${relay.error}).${retry}`;
}

// How this Mac's link to the relay is, in a word or two; hovering shows the whole sentence.
export function RelayPill({ status }: { status: RemoteStatus }) {
  const { relay, relayOrigin } = status;
  return (
    <span role="status" title={relayOrigin ? relayText(relay, relayOrigin) : undefined}>
      <RelayState status={status} />
    </span>
  );
}

function RelayState({ status: { relay, ownRelay } }: { status: RemoteStatus }) {
  if (ownRelay.signInNeeded) return <StatusPill tone="error">Sign-in expired</StatusPill>;
  if (relay.state === "connected") return <StatusPill tone="ok">Connected</StatusPill>;
  if (relay.state === "off") return <StatusPill tone="muted">Off</StatusPill>;
  return relay.error ? <StatusPill tone="error">Reconnecting</StatusPill> : <StatusPill tone="muted">Connecting</StatusPill>;
}
