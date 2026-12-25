import { type Device, day } from "../sharing";

export const ACCESS_TEXT: Record<Device["access"], string> = { full: "full access", read: "read access", asking: "waiting for your answer", refused: "refused" };

// The owner's devices, each with Remove: a removed device needs a new pairing link to get in again.
export function DeviceList({ devices, busy, onRemove }: { devices: Device[]; busy: boolean; onRemove: (key: string) => void }) {
  return devices.map((d) => (
    <li key={d.key} className="settings-row person">
      <span>
        <span>{d.name}</span>
        <span className="muted">
          added {day(d.added_at)} · {ACCESS_TEXT[d.access]}
        </span>
      </span>
      <button type="button" className="close" disabled={busy} aria-label={`Remove ${d.name}`} onClick={() => onRemove(d.key)}>
        Remove
      </button>
    </li>
  ));
}
