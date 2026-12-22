import { type RelayLink } from "./remote";

export function relayText(relay: RelayLink, origin: string) {
  if (relay.state === "connected") return `Connected to the relay at ${origin.replace(/^\w+:\/\//, "")}.`;
  if (relay.state === "off") return "Not connected to the relay: phone access and sharing are both off.";
  if (!relay.error) return "Connecting to the relay…";
  const retry = relay.retryIn ? ` Trying again in ${relay.retryIn} s.` : "";
  return `Cannot reach the relay (${relay.error}).${retry}`;
}

// One line on how this Mac's link to the relay is: phones and the people invited reach the Mac only through it.
// Nothing until a relay is set up. While it connects, a spinner; the Mac keeps failures back for the first 20 seconds.
export function RelayStatus({ relay, origin }: { relay: RelayLink; origin: string | null }) {
  if (!origin) return null;
  const connecting = relay.state === "connecting" && !relay.error;
  const failing = relay.state === "connecting" && relay.error;
  return (
    <p className={failing ? "error" : "muted"} role="status">
      {connecting && (
        <>
          <span className="spinner" aria-hidden="true" />{" "}
        </>
      )}
      {relayText(relay, origin)}
    </p>
  );
}
