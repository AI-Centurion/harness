// A small dot on the row that needs the user: red where something waits on them, pulsing red where an agent has
// stopped until they act (`label` says why), blue where something changed that they have not opened.
export const DOT_LABELS = { asking: "Waiting for you", blocked: "Stopped until you act", ready: "Ready to merge", unread: "Unread" };
export const Dot = ({ kind, label = DOT_LABELS[kind] }: { kind: keyof typeof DOT_LABELS; label?: string }) => (
  <span className={kind === "unread" || kind === "blocked" ? `dot ${kind}` : "dot"} role="img" aria-label={label} title={label} />
);
